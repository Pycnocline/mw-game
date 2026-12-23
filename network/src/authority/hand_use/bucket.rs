//! 服务端的舀水倒水：规则在 `mw_sandbox::bucket`，与单机同一份。这里核对手持、瞄准与目标格。

use crate::authority::block_table::reference;
use crate::authority::exec_act::Planned;
use crate::authority::exec_throw::SpawnView;
use crate::authority::exec_xp::neighbor;
use crate::authority::state::AuthorityState;
use anyhow::{anyhow, bail, Context, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_actions::reach::{check_aim, Sight};
use mw_actions::Outcome;
use mw_mod_drops::{DropsDomain, Intent as DropIntent};
use mw_mod_player::{Intent, Op, PlayerDomain, PlayerStage};
use mw_runtime::action::{Domain, Ledger, Reject, ResKey};
use mw_sandbox::bucket::{can_pour_into, filled_bucket, poured_block, EMPTY_BUCKET};
use mw_session::PlayerId;
use mw_world::{BlockRegistry, ChunkPos, CHUNK_SIZE};

/// 主手拿桶右键时给出舀取或倒出的计划；没拿桶、或这一下舀不起倒不出返回 `None`。
pub(in crate::authority) fn plan_use(
    st: &AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    (pos, face): ([i32; 3], u8),
    expect_rev: u64,
) -> Result<Option<Planned>> {
    let core = views.player.core(player.0).context("player missing")?;
    let active = core.active();
    let Some(held) = active.held() else {
        return Ok(None);
    };
    let key = views.player.registry().get(held.item).key.clone();
    let poured = poured_block(&key);
    if key != EMPTY_BUCKET && poured.is_none() {
        return Ok(None);
    }
    let blocks = reference()?;
    let name_at = |p| {
        let id = views.terrain.block(p)?;
        st.block_names.get(id.0 as usize).map(String::as_str)
    };
    // 舀的是点中的流体格；倒进的是点中方块朝命中面的相邻格。
    let (cell, block, swapped) = match poured {
        None => {
            let Some(filled) = name_at(pos).and_then(filled_bucket) else {
                return Ok(None);
            };
            (pos, "base:air", filled)
        }
        Some(source) => {
            let cell = neighbor(pos, face).context("bad face")?;
            let free = name_at(cell)
                .and_then(|n| blocks.lookup(n))
                .is_some_and(|id| can_pour_into(blocks, id));
            if !free {
                return Ok(None);
            }
            (cell, source, EMPTY_BUCKET)
        }
    };
    let eye = views.eye(player.0).context("player missing")?;
    // 流体不实心，舀取时把点中的那一格当作能被视线碰到。
    check_aim(eye, pos, Sight::Block, &|p| {
        p == pos || views.terrain.solid(p)
    })
    .map_err(|r| anyhow!("rejected: {r:?}"))?;
    let [x, y, z] = pos.map(|v| v.div_euclid(CHUNK_SIZE));
    if expect_rev != 0 && views.terrain.chunk_rev([x, y, z]) != Some(expect_rev) {
        bail!("stale chunk revision");
    }
    let mut stages = BaseStages::default();
    let id = views.terrain.block_id(block).context("block missing")?;
    stages.terrain.set(cell, id);
    if !st.creative(player) {
        let slot = u16::try_from(active.selected).context("slot")?;
        swap(st, views, player, (slot, &key, swapped), &mut stages)?;
    }
    let [x, y, z] = cell.map(|v| v.div_euclid(CHUNK_SIZE));
    Ok(Some(Planned {
        outcome: Outcome {
            stages,
            ledger: Ledger::default(),
            pins: Vec::new(),
            touched: Vec::new(),
            output: Vec::new(),
            handoff: None,
        },
        chunk: ChunkPos::new(x, y, z),
    }))
}

/// 手里的桶换成另一种；背包放不下时新桶掉在脚边。
fn swap(
    st: &AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    (slot, from, to): (u16, &str, &str),
    stages: &mut BaseStages,
) -> Result<()> {
    let from = ResKey::plain(from.to_owned());
    let to = ResKey::plain(to.to_owned());
    let intent = |op| Intent {
        player: player.0,
        expect_rev: None,
        op,
    };
    let op = Op::SwapOne {
        slot,
        from: from.clone(),
        to: to.clone(),
    };
    let (checked, spill) = match PlayerDomain::check(views.player, &intent(op)) {
        Err(Reject::NoSpace { .. }) => {
            let take = Op::TakeSlot {
                slot,
                key: from,
                count: 1,
            };
            (PlayerDomain::check(views.player, &intent(take)), true)
        }
        other => (other, false),
    };
    let checked = checked.map_err(|r| anyhow!("{r:?}"))?;
    let mut stage = PlayerStage::default();
    PlayerDomain::apply(views.player, &mut stage, &checked.plan).map_err(|r| anyhow!("{r:?}"))?;
    stages.player = stage;
    if spill {
        let feet = views
            .player
            .core(player.0)
            .context("player missing")?
            .pose
            .pos;
        let at = [feet[0], feet[1] + 0.5, feet[2]].map(|v| v as f32);
        let view = SpawnView::new(st);
        let drop = DropIntent::Spawn {
            pos: at,
            vel: [0.0, 2.0, 0.0],
            key: to,
            count: 1,
            delay_ms: 500,
        };
        let checked = DropsDomain::check(&view, &drop).map_err(|r| anyhow!("{r:?}"))?;
        DropsDomain::apply(&view, &mut stages.drops, &checked.plan)
            .map_err(|r| anyhow!("{r:?}"))?;
    }
    Ok(())
}
