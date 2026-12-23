//! 掉落物修订还包括物理刻。重放交接前只补掉落的这些刻，世界钟和其他系统保持存档边界。
//! 新日志的写者和操作号之后带零字节、原刻长、游戏时刻和交接前的生成与取走总量。
//! 旧载荷首字节是 1（差量）或文本，仍按原样核对，不能用补算掩盖缺失的生成或取走。

use super::state::{split_qualified, AuthorityState};
use anyhow::{ensure, Context, Result};
use mw_journal::Record;
use mw_mod_drops::{DropsSnapshot, DropsSystem, DROPS_ID};

/// 每个维度最近一次交接时的掉落时钟，仅用于这次重放。
pub(super) type Clocks = std::collections::BTreeMap<String, (u64, u64)>;
const HEADER: usize = 1 + 4 + 8 * 5;

pub(super) fn header(st: &AuthorityState, bytes: &mut Vec<u8>) {
    if let Some((_, snap)) = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID) {
        bytes.push(0);
        bytes.extend(st.world.tick_ms().to_le_bytes());
        bytes.extend(snap.now_ms.to_le_bytes());
        bytes.extend(snap.total_spawned.to_le_bytes());
        bytes.extend(snap.total_picked.to_le_bytes());
        // 空域休眠后由下一次生成重新起钟。最后一次物理刻与新堆出生时刻可能不同。
        let anchor = if snap.drop_count == 0 {
            st.world.now_ms()
        } else {
            snap.now_ms
        };
        bytes.extend(anchor.to_le_bytes());
        bytes.extend(
            st.handoff
                .as_ref()
                .map_or(0, |log| log.first_seq)
                .to_le_bytes(),
        );
    }
}

pub(super) fn payload(data: &[u8]) -> Result<&[u8]> {
    if data.first() == Some(&0) {
        data.get(HEADER..).context("incomplete drops header")
    } else {
        Ok(data)
    }
}

/// 仅在修订落后时恢复物理步；已含记录和旧日志继续由通用的修订核对处理。
pub(super) fn before(
    st: &mut AuthorityState,
    rec: &Record,
    name: &str,
    pre: u64,
    clocks: &mut Clocks,
) -> Result<()> {
    let (domain, dim) = split_qualified(name)?;
    if domain != DROPS_ID {
        return Ok(());
    }
    let data = rec
        .domains
        .iter()
        .find(|d| d.name == name)
        .and_then(|d| d.stage.get(16..))
        .context("missing drops stage")?;
    if data.first() != Some(&0) {
        return Ok(());
    }
    let head = data.get(..HEADER).context("incomplete drops header")?;
    let dt = u32::from_le_bytes(head[1..5].try_into()?);
    let now = u64::from_le_bytes(head[5..13].try_into()?);
    let spawned = u64::from_le_bytes(head[13..21].try_into()?);
    let picked = u64::from_le_bytes(head[21..29].try_into()?);
    let anchor = u64::from_le_bytes(head[29..37].try_into()?);
    let session = u64::from_le_bytes(head[37..45].try_into()?);
    st.in_dim(&dim, |st| {
        let (rev, snap) = st
            .world
            .snapshot_of::<DropsSnapshot>(DROPS_ID)
            .context("missing drops")?;
        if rev > pre {
            return Ok(());
        }
        ensure!(
            snap.total_spawned == spawned && snap.total_picked == picked,
            "drops handoff totals disagree"
        );
        let ticks = pre - rev;
        // 每次开服从最近一次世界存档起算，跨次重放不能把前一轮的末尾当新起点。
        let base = match clocks.insert(name.to_owned(), (session, anchor)) {
            Some((last, ms)) if last == session => ms,
            Some(_) => st.world.now_ms(),
            None => snap.now_ms,
        };
        if ticks == 0 {
            return Ok(());
        }
        let span = now.saturating_sub(base);
        ensure!(
            dt > 0 && span >= ticks && span <= ticks.saturating_mul(u64::from(dt)),
            "invalid drops tick span"
        );
        // 重放前同步真实地形场与附着空间解析器，避免重放误落到默认平面。
        st.sync_drop_fields();
        // 统一有理 120 Hz 按绝对边界取整。按修订数切分同一时间段，累计物理步和顺序与现场相同。
        let at = |i: u64| base + ((u128::from(span) * u128::from(i)) / u128::from(ticks)) as u64;
        for i in 0..ticks {
            DropsSystem::replay_physics_tick(&mut st.world, at(i), at(i + 1))
                .map_err(|e| anyhow::anyhow!("drops tick replay: {e:?}"))?;
        }
        Ok(())
    })?
}
