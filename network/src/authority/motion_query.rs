//! 机器动静查询（`MWM1`）：客户端报上看得见的机器主格，取回每台在转、停着还是故障，只用于画面。
//!
//! 请求为标记、32 字节票据和若干组三个小端 `i32` 坐标；回复按同样顺序每台一个字节，
//! 编号见 [`Motion`]。没有授权的区块和没有机器的地方都答停着。

use super::service::AuthorityService;
use super::state::{AuthorityState, SimRequest};
use anyhow::{ensure, Context, Result};
use mw_factory_host::Motion;
use mw_world::BlockPos;
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::oneshot;

pub(crate) const MOTION_REQUEST: &[u8; 4] = b"MWM1";
/// 一次最多问多少台。连同票据仍在单个请求的长度上限之内。
pub const MAX_MOTIONS: usize = 512;
/// 一个坐标的字节数。
const CELL: usize = 12;

/// 排进模拟线程的一次查询。
pub(super) struct Query {
    ticket: [u8; 32],
    cells: Vec<[i32; 3]>,
    reply: oneshot::Sender<Result<Vec<u8>>>,
}

impl Query {
    /// 按玩家当前所在维度读。
    pub(super) fn respond(self, st: &mut AuthorityState) {
        let dim = super::dim_route::issuer_dim(st, &self.ticket);
        let res = st
            .in_dim(&dim, |st| answer(st, &self.ticket, &self.cells))
            .and_then(|r| r);
        let _ = self.reply.send(res);
    }
}

pub(super) fn answer(
    st: &AuthorityState,
    ticket: &[u8; 32],
    cells: &[[i32; 3]],
) -> Result<Vec<u8>> {
    st.grants
        .authorize_any(ticket)
        .context("machine access denied")?;
    let look = |pos: &[i32; 3]| {
        let host = st.factory.as_ref()?;
        let chunk = super::command::chunk_of_block(pos);
        st.grants.authorize(ticket, chunk)?;
        Some(host.motion(BlockPos::new(pos[0], pos[1], pos[2])))
    };
    Ok(cells
        .iter()
        .map(|pos| look(pos).unwrap_or_default() as u8)
        .collect())
}

/// 请求全文。超出 [`MAX_MOTIONS`] 的不发。
pub(crate) fn request_bytes(ticket: &[u8; 32], cells: &[[i32; 3]]) -> Vec<u8> {
    let mut req = MOTION_REQUEST.to_vec();
    req.extend_from_slice(ticket);
    for v in cells.iter().take(MAX_MOTIONS).flatten() {
        req.extend(v.to_le_bytes());
    }
    req
}

/// 请求体里的坐标，拒绝超长和半截的坐标。
fn decode_cells(raw: &[u8]) -> Result<Vec<[i32; 3]>> {
    ensure!(
        raw.len() <= MAX_MOTIONS * CELL && raw.len().is_multiple_of(CELL),
        "bad motion request"
    );
    let int = |b: &[u8]| i32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    Ok(raw
        .chunks_exact(CELL)
        .map(|c| [int(&c[..4]), int(&c[4..8]), int(&c[8..])])
        .collect())
}

/// 读回复，台数必须和问的一样。
pub(crate) fn decode_reply(bytes: &[u8], asked: usize) -> Result<Vec<Motion>> {
    ensure!(bytes.len() == asked, "motion reply has the wrong length");
    bytes
        .iter()
        .map(|b| Motion::from_code(*b).context("unknown machine motion"))
        .collect()
}

impl AuthorityService {
    pub(crate) async fn respond_motion(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        let mut raw = Vec::new();
        let most = (MAX_MOTIONS * CELL) as u64;
        reader.take(most + 1).read_to_end(&mut raw).await?;
        self.check_player_access(&ticket)?;
        let cells = decode_cells(&raw)?;
        let (reply, rx) = oneshot::channel();
        self.queue.request(SimRequest::MotionQuery(Query {
            ticket,
            cells,
            reply,
        }))?;
        rx.await.context("authority stopped")?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_survive_the_wire_and_odd_lengths_are_refused() {
        let cells = vec![[1, -2, 3], [i32::MIN, 0, i32::MAX]];
        let req = request_bytes(&[7; 32], &cells);
        assert_eq!(decode_cells(&req[36..]).unwrap(), cells);
        assert!(decode_cells(&req[36..req.len() - 1]).is_err());
        assert!(decode_cells(&vec![0; (MAX_MOTIONS + 1) * CELL]).is_err());
        let many = request_bytes(&[7; 32], &vec![[0; 3]; MAX_MOTIONS + 9]);
        assert_eq!(decode_cells(&many[36..]).unwrap().len(), MAX_MOTIONS);
        assert!(many.len() <= crate::limits::MAX_REQUEST);
    }

    #[test]
    fn replies_must_match_what_was_asked() {
        let all = [Motion::Idle, Motion::Run, Motion::Fault];
        assert_eq!(decode_reply(&[0, 1, 2], 3).unwrap(), all);
        assert!(decode_reply(&[0, 1], 3).is_err());
        assert!(decode_reply(&[3], 1).is_err());
    }
}
