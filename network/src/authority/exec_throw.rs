//! 丢出在实时服上的落地：核对用的掉落域视图，和把生成差量改写成掉落域的文本命令。
//!
//! 实时服的掉落域还没接物品表（`DropsModule` 不带 `ItemRegistry`），键式的生成差量提交不了，
//! 与 `death_scatter` 一样走掉落域现有的文本命令 `spawn`，物品用世界物品表（`items.names`）里的序号。
//! 所以世界没有显式物品表、或被丢的物品不在表里（带附加数据的也不行）时丢出被拒，物品留在身上，一件不丢。
//! 命令里的位置与速度取毫米，与重放时读到的字节一致。

use super::death_scatter::{table_index, DROP_CAP};
use super::state::AuthorityState;
use anyhow::{anyhow, bail, Result};
use mw_items::ItemRegistry;
use mw_mod_drops::{DropStack, DropsRead, DropsSnapshot, DropsStage, DROPS_ID};
use std::sync::Arc;

/// 生成核对用的掉落域视图：只回答域修订、剩余容量和堆叠上限。
pub(super) struct SpawnView {
    rev: u64,
    room: u32,
    reg: Arc<ItemRegistry>,
}

impl SpawnView {
    pub(super) fn new(st: &AuthorityState) -> Self {
        let piles = st
            .world
            .snapshot_of::<DropsSnapshot>(DROPS_ID)
            .map_or(DROP_CAP, |(_, s)| s.drop_count);
        Self {
            rev: st.world.revision(DROPS_ID).unwrap_or(0),
            room: DROP_CAP.saturating_sub(piles) as u32,
            reg: st.players.reg.clone(),
        }
    }
}

impl DropsRead for SpawnView {
    fn get(&self, _id: u64) -> Option<DropStack> {
        None
    }

    fn near(&self, _pos: [f32; 3], _r: f32) -> Vec<DropStack> {
        Vec::new()
    }

    fn rev(&self) -> u64 {
        self.rev
    }

    fn room(&self) -> u32 {
        self.room
    }

    fn max_stack(&self, item: &str) -> Option<u32> {
        self.reg.id(item).map(|id| self.reg.max_stack(id))
    }
}

/// 掉落差量对应的世界写入载荷。只有一次生成、没有取走的差量（丢出）改写成 `spawn` / `spawn_in` 文本命令；
/// 其余差量（拾取）按原样编码。玩家位于附着空间内时携带 `(dim, space_id, frame)`。
pub(super) fn payload(
    st: &AuthorityState,
    player: mw_session::PlayerId,
    stage: &DropsStage,
) -> Result<Vec<u8>> {
    use mw_runtime::action::Stage;
    let [spawn] = stage.spawns() else {
        if stage.spawns().is_empty() {
            return Ok(Stage::encode(stage));
        }
        bail!("unsupported drops stage");
    };
    if stage.remaining().next().is_some() || spawn.scatter {
        bail!("unsupported drops stage");
    }
    let item = table_index(st, &spawn.key).ok_or_else(|| anyhow!("item not in world table"))?;
    let mm = |v: [f32; 3]| v.map(|c| (c * 1000.0).round() as i32);
    let (pos, vel) = (mm(spawn.pos), mm(spawn.vel));
    if let Some(aboard) = st.aboard(player) {
        let loc = mw_mod_drops::DropLocation::in_space(st.cur_dim.as_str(), aboard.space);
        return Ok(format!(
            "spawn_in {} {} {} {} {} {} {item} {} {} {} 1 {} {}",
            pos[0],
            pos[1],
            pos[2],
            vel[0],
            vel[1],
            vel[2],
            spawn.count,
            spawn.delay_ms,
            loc.dim,
            aboard.space,
            loc.frame
        )
        .into_bytes());
    }
    Ok(format!(
        "spawn {} {} {} {} {} {} {item} {} {}",
        pos[0], pos[1], pos[2], vel[0], vel[1], vel[2], spawn.count, spawn.delay_ms
    )
    .into_bytes())
}
