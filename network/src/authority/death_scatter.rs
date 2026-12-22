//! 遗物箱放不下或找不到落点时的退路：把背包里本该进箱的物品作为掉落物散在原地。
//!
//! 与遗物箱搬的是同一批物品（主背包加收纳包，背部槽、升级槽与副手留身上）。
//! 实时服的掉落域还没接物品表（`DropsModule` 不带 `ItemRegistry`），键式的 `Scatter` 意图
//! 在这里无法提交，所以走掉落域现有的文本命令 `scatter`：物品用世界物品表（`items.names`）里的序号。
//! 因此：
//! - 物品不在世界物品表里、带附加数据、或世界没有显式物品表时，这一种留在身上，一件不丢；
//! - 一条文本命令只能散一种物品，所以每种物品一步：玩家域扣这些件数，掉落域散对应堆，
//!   每步各自先落日志再提交（见 `death_commit`）。玩家暂存是累计的绝对写入，后一步含前一步。
//!   崩溃只会让后面几种留在身上，不会丢也不会多。
//!
//! 掉落的世界写者用专用编号，操作号取掉落域修订加一，与玩家普通操作互不占用。

use super::death_commit::Step;
use super::state::AuthorityState;
use anyhow::Result;
use mw_journal::Handoff;
use mw_mod_drops::{DropsSnapshot, DROPS_ID};
use mw_mod_player::{Intent as PlayerIntent, Op, PlayerDomain, PlayerStage};
use mw_runtime::action::{Domain, ResKey};
use mw_session::PlayerId;
use std::collections::BTreeMap;

/// 死亡散落用的世界写者编号，不会与玩家号相撞。
pub(super) const DEATH_WRITER: u64 = crate::authority::writers::DEATH;

/// 掉落域的堆数上限与单堆件数，与 `mw-drops` 的默认参数一致；超过的种类留在身上。
pub(super) const DROP_CAP: usize = 512;
pub(super) const PILE: u32 = 64;

/// 玩家主背包与收纳包里的全部物品，按物品键合并。
pub(super) fn belongings(st: &AuthorityState, player: PlayerId) -> BTreeMap<ResKey, u32> {
    let mut all = BTreeMap::new();
    let Some(core) = st.players.state.core(player.0) else {
        return all;
    };
    let reg = st.players.registry();
    let inv = core.active();
    for s in [&inv.inv, &inv.pack]
        .into_iter()
        .flat_map(|i| i.slots().iter().flatten())
    {
        let data = s
            .data
            .and_then(|d| reg.try_item_data(d))
            .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
            .unwrap_or_default();
        let n = all
            .entry(ResKey::new(reg.get(s.item).key.clone(), data))
            .or_insert(0u32);
        *n = n.saturating_add(s.count);
    }
    all
}

/// 物品键在世界物品表里的序号，不在或带附加数据时为 `None`。
pub(super) fn table_index(st: &AuthorityState, key: &ResKey) -> Option<u32> {
    if !key.data.is_empty() || !st.explicit_items {
        return None;
    }
    let bare = key.item.strip_prefix("base:").unwrap_or(&key.item);
    st.items
        .names()
        .iter()
        .position(|n| n.strip_prefix("base:").unwrap_or(n) == bare)
        .map(|i| i as u32)
}

/// 规划散落：每种散得下的物品一步。掉落域未挂载或一件也散不了时为空，物品留在身上。
pub(super) fn plan(st: &AuthorityState, player: PlayerId, at: [f64; 3]) -> Result<Vec<Step>> {
    let Some((_, snap)) = st.world.snapshot_of::<DropsSnapshot>(DROPS_ID) else {
        return Ok(Vec::new());
    };
    let mut piles = snap.drop_count;
    let mm = at.map(|v| (v * 1000.0).floor() as i64);
    let mut steps = Vec::new();
    let mut stage = PlayerStage::default();
    for (key, count) in belongings(st, player) {
        let Some(item) = table_index(st, &key) else {
            continue;
        };
        let need = count.div_ceil(PILE) as usize;
        if piles + need > DROP_CAP {
            continue;
        }
        let take = PlayerIntent {
            player: player.0,
            expect_rev: None,
            op: Op::Take { key, count },
        };
        // 在累计暂存上叠加；失败则这一种不动。
        let mut next = stage.clone();
        let ok = PlayerDomain::check(&st.players.state, &take)
            .and_then(|c| PlayerDomain::apply(&st.players.state, &mut next, &c.plan))
            .is_ok();
        if !ok {
            continue;
        }
        stage = next;
        piles += need;
        steps.push(Step {
            player: stage.clone(),
            drops: Some(
                format!("scatter {} {} {} {item} {count} 0", mm[0], mm[1], mm[2]).into_bytes(),
            ),
            handoff: Handoff::Relic,
            ..Step::default()
        });
    }
    Ok(steps)
}
