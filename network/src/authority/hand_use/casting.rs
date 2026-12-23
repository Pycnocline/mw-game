//! 联机的砂床：规则在 `mw_casting`，与单机同一份。
//!
//! 砂床和手艺簿按维度各存一份，整份写在 `authority-casting` 域里，改动走交接日志，
//! 浇铸时扣铜锡、发铸件和记手艺同批提交。客户端只送整张砂床（意图 `casting`），
//! 打开窗口时经机器窗口查询取回。

use super::campfire::{block_at, terrain};
use crate::authority::handoff::Ledger;
use crate::authority::handoff_hook::Part;
use crate::authority::state::AuthorityState;
use anyhow::{anyhow, bail, ensure, Context, Result};
use mw_casting::{Beds, COPPER, TIN};
use mw_journal::Handoff;
use mw_mod_player::{Mode, Op};
use mw_runtime::action::ResKey;
use mw_sandbox::campfire::is_campfire;
use mw_sandbox::casting_bed::CASTING_BED;
use mw_save::StateStore;
use mw_session::{Digest, OpId, PlayerId};
use std::collections::BTreeMap;

/// 意图的目标系统名。
pub(in crate::authority) const SYSTEM: &str = "casting";
/// 日志域名，也是存档域名。
pub(in crate::authority) const DOMAIN: &str = "authority-casting";
/// 交接日志里的写者编号。
const WRITER: u64 = crate::authority::writers::CASTING;

type Dims = BTreeMap<String, Beds>;

/// 全部维度的砂床。
#[derive(Default)]
pub(in crate::authority) struct CastingHost {
    pub(in crate::authority) rev: u64,
    dims: Dims,
}

impl CastingHost {
    pub(in crate::authority) fn open(store: &mut dyn StateStore) -> Result<Self> {
        let mut host = Self::default();
        if let Some(bytes) = store.read_state(DOMAIN)? {
            host.load(&bytes)?;
        }
        Ok(host)
    }

    pub(in crate::authority) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        // 没人用过砂床的服务器不多写一个域。
        if self.rev > 0 {
            store.write_state(DOMAIN, &encode(self.rev, &self.dims))?;
        }
        Ok(())
    }

    fn load(&mut self, bytes: &[u8]) -> Result<()> {
        let mut rest = bytes;
        let mut take = |n: usize| -> Result<&[u8]> {
            ensure!(rest.len() >= n, "{DOMAIN} 记录截断了");
            let (head, tail) = rest.split_at(n);
            rest = tail;
            Ok(head)
        };
        let rev = u64::from_le_bytes(take(8)?.try_into()?);
        let mut dims = Dims::new();
        for _ in 0..take(1)?[0] {
            let len = usize::from(take(1)?[0]);
            let dim = String::from_utf8(take(len)?.to_vec())?;
            let len = u32::from_le_bytes(take(4)?.try_into()?) as usize;
            let beds = Beds::decode(take(len)?).map_err(|e| anyhow!(e))?;
            dims.insert(dim, beds);
        }
        ensure!(rest.is_empty(), "{DOMAIN} 记录长度不对");
        (self.rev, self.dims) = (rev, dims);
        Ok(())
    }

    /// `dim` 的砂床，手艺簿并上其他维度会的：手艺跟着人走。
    fn view(&self, dim: &str) -> Beds {
        let mut beds = self.dims.get(dim).cloned().unwrap_or_default();
        for other in self.dims.values() {
            beds.learn_from(other);
        }
        beds
    }
}

fn encode(rev: u64, dims: &Dims) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(rev.to_le_bytes());
    out.push(dims.len() as u8);
    for (dim, beds) in dims {
        out.push(dim.len() as u8);
        out.extend(dim.as_bytes());
        let bytes = beds.encode();
        out.extend((bytes.len() as u32).to_le_bytes());
        out.extend(bytes);
    }
    out
}

/// 重放日志里的整份砂床。
pub(in crate::authority) fn redo(
    st: &mut AuthorityState,
    stage: &[u8],
    post_rev: u64,
) -> Result<()> {
    st.casting.load(stage)?;
    if st.casting.rev != post_rev {
        bail!("domain {DOMAIN} redone to revision {}", st.casting.rev);
    }
    Ok(())
}

fn name_at(st: &AuthorityState, at: [i32; 3]) -> Option<&str> {
    let id = block_at(terrain(st).ok()?, at)?;
    st.block_names.get(id.0 as usize).map(String::as_str)
}

/// 当前维度 `pos` 处砂床的窗口字节；那里不是砂床返回 `None`。
pub(in crate::authority) fn window(st: &AuthorityState, pos: [i32; 3]) -> Option<Vec<u8>> {
    let bed = name_at(st, pos) == Some(CASTING_BED);
    bed.then(|| mw_casting::window(&st.casting.view(st.cur_dim.as_str()), pos))
}

/// 执行一条砂床意图：`set` 只存砂床，`pour` 存了再浇一炉。
pub(in crate::authority) fn apply(
    st: &mut AuthorityState,
    player: PlayerId,
    verb: &str,
    arg: &str,
    now: u64,
) -> Result<()> {
    let (pos, bed) = mw_casting::parse_bed(arg).map_err(|e| anyhow!(e))?;
    let pouring = match verb {
        "set" => false,
        "pour" => true,
        _ => bail!("unknown casting verb"),
    };
    ensure!(
        crate::authority::factory_query::in_reach(st, player, pos),
        "够不着砂床"
    );
    ensure!(name_at(st, pos) == Some(CASTING_BED), "那里没有砂床");
    let dim = st.cur_dim.as_str().to_owned();
    let mut next = st.casting.dims.clone();
    let beds = next.entry(dim).or_default();
    beds.set(pos, bed.clone());
    let mut ops = Vec::new();
    if pouring {
        let [x, y, z] = pos;
        let mut near = (-1..=1).flat_map(|dx| (-1..=1).map(move |dz| [x + dx, y, z + dz]));
        ensure!(
            near.any(|p| name_at(st, p).is_some_and(is_campfire)),
            "砂床旁边没有篝火"
        );
        if beds.pour(pos).done() {
            let key = |item: &str| ResKey::plain(item.to_owned());
            let creative = st
                .players
                .state
                .core(player.0)
                .context("player missing")?
                .mode
                == Mode::Creative;
            let metals = [(COPPER, bed.layout().copper), (TIN, bed.tin)];
            for (item, count) in metals {
                if !creative && count > 0 {
                    let key = key(item);
                    ops.push(Op::Take { key, count });
                }
            }
            for item in bed.layout().molds.iter().filter_map(|m| m.item) {
                let key = key(item);
                ops.push(Op::Give { key, count: 1 });
            }
        }
    }
    let part = Part {
        name: DOMAIN.to_owned(),
        pre: st.casting.rev,
        post: st.casting.rev + 1,
        stage: encode(st.casting.rev + 1, &next),
    };
    let mut parts = vec![part];
    let mut spent = None;
    if !ops.is_empty() {
        let stage = st
            .players
            .plan_all(player, ops)
            .context("铜锡不够或背包放不下")?;
        parts.extend(st.player_part(player, &stage));
        spent = Some(stage);
    }
    let who = (
        PlayerId(WRITER),
        OpId(st.casting.rev + 1),
        st.world.now_ms(),
        Digest(0),
    );
    st.log_parts(Ledger::Server, who, Handoff::None, parts, &[])?;
    st.casting.rev += 1;
    st.casting.dims = next;
    if let Some(stage) = spent {
        st.players.commit_player(player, stage, now);
    }
    Ok(())
}
