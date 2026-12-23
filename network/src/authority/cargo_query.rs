//! 管里在途货的位置查询（`MWG1`）：客户端按票据和自己的位置，取回周围管里货物的画面位置。
//!
//! 请求为标记、32 字节票据与三个小端 `i32` 的中心方块坐标。服务端只回中心附近 [`RADIUS`] 格内、
//! 且区块在该玩家授权范围内的货，最多 [`MAX_MARKS`] 包，离中心近的优先。没有工厂线时回空表。
//! 回复先是停靠点段（见 `dock_codec`）、标签段（见 `label_codec`）、断面段（见 `cut_codec`）、机器进出面段（见 `face_codec`）、
//! 搬运车段（见 `cart_codec`）和货船段（见 `ship_codec`），后面是货：
//! `数量 u32 · 每包 [格 3×i32 · 标志 u8（1 有来向，2 有去向）· 来向 3×i32? · 去向 3×i32? ·
//! 千分进度 u16 · 每秒千分 u16 · 件数 u16 · 颜色 u32]`，全部小端。

use super::cart_codec::{decode_carts, encode_carts, MAX_CARTS, MAX_CART_BYTES};
use super::chest_query::encode_pos;
use super::cut_codec::{decode_cuts, encode_cuts, MAX_CUT_BYTES};
use super::dock_codec::{decode_docks, encode_docks, MAX_DOCK_BYTES};
use super::face_codec::{decode_faces, encode_faces, MAX_FACE_BYTES};
use super::label_codec::{decode_labels, encode_labels, MAX_LABEL_BYTES};
use super::service::AuthorityService;
use super::ship_codec::{decode_ships, encode_ships, MAX_SHIPS, MAX_SHIP_BYTES};
use super::state::{AuthorityState, SimRequest};
use anyhow::{bail, ensure, Context, Result};
use mw_factory_host::{CargoMark, ShipMark, WorkshopMarks};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::oneshot;

pub(crate) const CARGO_REQUEST: &[u8; 4] = b"MWG1";
/// 回复里最多的货包数。
pub const MAX_MARKS: usize = 1024;
/// 只回中心各轴这么多格以内的货。
pub const RADIUS: i32 = 48;
/// 货船又大又远也看得见，水平这么多格以内都回。
pub const SHIP_RADIUS: i32 = 320;
const MAX_ENTRY: usize = 12 + 1 + 24 + 2 + 2 + 2 + 4;

/// 编码为规范小端字节。
pub fn encode_marks(marks: &[CargoMark]) -> Result<Vec<u8>> {
    ensure!(marks.len() <= MAX_MARKS, "too many cargo marks");
    let mut out = Vec::with_capacity(4 + marks.len() * MAX_ENTRY);
    out.extend_from_slice(&(marks.len() as u32).to_le_bytes());
    for m in marks {
        out.extend_from_slice(&encode_pos(m.cell));
        out.push(u8::from(m.from.is_some()) | (u8::from(m.to.is_some()) << 1));
        for side in [m.from, m.to].into_iter().flatten() {
            out.extend_from_slice(&encode_pos(side));
        }
        out.extend_from_slice(&(m.permille.min(1000) as u16).to_le_bytes());
        out.extend_from_slice(&(m.rate.min(u32::from(u16::MAX)) as u16).to_le_bytes());
        out.extend_from_slice(&(m.count.min(u32::from(u16::MAX)) as u16).to_le_bytes());
        out.extend_from_slice(&m.color.to_le_bytes());
    }
    Ok(out)
}

struct Cur<'a>(&'a [u8]);

impl Cur<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8]> {
        ensure!(self.0.len() >= n, "truncated cargo reply");
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn pos(&mut self) -> Result<[i32; 3]> {
        let raw = self.take(12)?;
        Ok(std::array::from_fn(|i| {
            i32::from_le_bytes(raw[i * 4..i * 4 + 4].try_into().unwrap_or([0; 4]))
        }))
    }
}

/// 解码并拒绝超量、截断、多余字节和未知标志。
pub fn decode_marks(bytes: &[u8]) -> Result<Vec<CargoMark>> {
    let mut r = Cur(bytes);
    let n = u32::from_le_bytes(r.take(4)?.try_into()?) as usize;
    ensure!(n <= MAX_MARKS, "too many cargo marks");
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let cell = r.pos()?;
        let flags = r.take(1)?[0];
        if flags > 3 {
            bail!("invalid cargo flags");
        }
        let from = if flags & 1 != 0 { Some(r.pos()?) } else { None };
        let to = if flags & 2 != 0 { Some(r.pos()?) } else { None };
        let permille = u32::from(u16::from_le_bytes(r.take(2)?.try_into()?));
        let rate = u32::from(u16::from_le_bytes(r.take(2)?.try_into()?));
        let count = u32::from(u16::from_le_bytes(r.take(2)?.try_into()?));
        let color = u32::from_le_bytes(r.take(4)?.try_into()?);
        out.push(CargoMark {
            cell,
            from,
            to,
            permille: permille.min(1000),
            rate,
            count,
            color,
        });
    }
    ensure!(r.0.is_empty(), "trailing cargo bytes");
    Ok(out)
}

/// 从回复流读出各段，长度先于分配被限制。
pub(crate) async fn read_marks(reader: &mut (impl AsyncRead + Unpin)) -> Result<WorkshopMarks> {
    let mut bytes = Vec::new();
    reader
        .take(
            (MAX_DOCK_BYTES
                + MAX_LABEL_BYTES
                + MAX_CUT_BYTES
                + MAX_FACE_BYTES
                + MAX_CART_BYTES
                + MAX_SHIP_BYTES
                + 4
                + MAX_MARKS * MAX_ENTRY
                + 1) as u64,
        )
        .read_to_end(&mut bytes)
        .await?;
    let (docks, rest) = decode_docks(&bytes)?;
    let (labels, rest) = decode_labels(rest)?;
    let (cuts, rest) = decode_cuts(rest)?;
    let (faces, rest) = decode_faces(rest)?;
    let (carts, rest) = decode_carts(rest)?;
    let (ships, cargo) = decode_ships(rest)?;
    Ok(WorkshopMarks {
        cargo: decode_marks(cargo)?,
        faces,
        carts,
        docks,
        ships,
        labels,
        cuts,
    })
}

/// 在模拟线程上筛出中心附近、区块已授权的货，近的在前。
pub(super) fn answer(
    st: &AuthorityState,
    ticket: &[u8; 32],
    center: [i32; 3],
) -> Result<WorkshopMarks> {
    st.grants
        .authorize(ticket, super::command::chunk_of_block(&center))
        .context("cargo access denied")?;
    let Some(host) = &st.factory else {
        return Ok(Default::default());
    };
    let near = |c: [i32; 3]| (0..3).all(|i| (c[i] - center[i]).abs() <= RADIUS);
    let dist = |c: [i32; 3]| {
        (0..3)
            .map(|i| i64::from(c[i] - center[i]).pow(2))
            .sum::<i64>()
    };
    let mut marks: Vec<CargoMark> = host
        .pipe_cargo()
        .into_iter()
        .filter(|m| near(m.cell))
        .filter(|m| {
            st.grants
                .authorize(ticket, super::command::chunk_of_block(&m.cell))
                .is_some()
        })
        .collect();
    marks.sort_by_key(|m| (dist(m.cell), m.cell, m.permille));
    marks.truncate(MAX_MARKS);
    let mut faces = host.face_marks(center, RADIUS);
    faces.retain(|m| {
        st.grants
            .authorize(ticket, super::command::chunk_of_block(&m.cell))
            .is_some()
    });
    // 两头、转折点和现在所在的区块都要在授权范围内，路线不透露看不到的地方。
    let mut carts = host.cart_marks(center, RADIUS);
    carts.retain(|m| {
        let here = m.position().map(|v| v.floor() as i32);
        [m.from, m.to, here].iter().chain(&m.route).all(|c| {
            let chunk = super::command::chunk_of_block(c);
            st.grants.authorize(ticket, chunk).is_some()
        })
    });
    carts.sort_by_key(|m| dist(m.position().map(|v| v.floor() as i32)));
    carts.truncate(MAX_CARTS);
    // 船现在所在的区块要在授权范围内；两头的船位不必，船总得开到看不见的地方去。
    let mut ships = host.ship_marks(center, SHIP_RADIUS);
    let place = |m: &ShipMark| m.pose().at.map(|v| v.floor() as i32);
    ships.retain(|m| {
        let chunk = super::command::chunk_of_block(&place(m));
        st.grants.authorize(ticket, chunk).is_some()
    });
    ships.sort_by_key(|m| dist(place(m)));
    ships.truncate(MAX_SHIPS);
    Ok(WorkshopMarks {
        cargo: marks,
        faces,
        carts,
        docks: host.dock_spots(),
        ships,
        labels: host.label_marks(center),
        cuts: host.vault_cuts(center, RADIUS),
    })
}

/// 排进模拟线程的一次查询。
pub(super) struct Query {
    ticket: [u8; 32],
    center: [i32; 3],
    reply: oneshot::Sender<Result<WorkshopMarks>>,
}

impl Query {
    /// 按玩家当前所在维度读。
    pub(super) fn respond(self, st: &mut AuthorityState) {
        let dim = super::dim_route::issuer_dim(st, &self.ticket);
        let res = st
            .in_dim(&dim, |st| answer(st, &self.ticket, self.center))
            .and_then(|r| r);
        let _ = self.reply.send(res);
    }
}

impl AuthorityService {
    pub(crate) async fn respond_cargo(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        let mut raw = [0u8; 12];
        reader.read_exact(&mut raw).await?;
        self.check_player_access(&ticket)?;
        let center = std::array::from_fn(|i| {
            i32::from_le_bytes(raw[i * 4..i * 4 + 4].try_into().unwrap_or([0; 4]))
        });
        let (reply, rx) = oneshot::channel();
        self.queue.request(SimRequest::CargoQuery(Query {
            ticket,
            center,
            reply,
        }))?;
        let marks = rx.await.context("authority stopped")??;
        let mut out = encode_docks(&marks.docks);
        out.extend(encode_labels(&marks.labels));
        out.extend(encode_cuts(&marks.cuts));
        out.extend(encode_faces(&marks.faces));
        out.extend(encode_carts(&marks.carts));
        out.extend(encode_ships(&marks.ships));
        out.extend(encode_marks(&marks.cargo)?);
        Ok(out)
    }
}

/// 请求体：标记、票据、中心坐标。
pub(crate) fn request_bytes(ticket: &[u8; 32], center: [i32; 3]) -> Vec<u8> {
    let mut req = Vec::with_capacity(CARGO_REQUEST.len() + 44);
    req.extend_from_slice(CARGO_REQUEST);
    req.extend_from_slice(ticket);
    req.extend_from_slice(&encode_pos(center));
    req
}
