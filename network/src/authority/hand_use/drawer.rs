//! 服务端给抽屉柜装加深件：容量规则在 `mw_mod_containers::deepen`，与单机同一份。

use crate::authority::exec_act::Planned;
use anyhow::{anyhow, Context, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_actions::reach::{check_aim, Sight};
use mw_actions::Outcome;
use mw_mod_containers::{deepen, drawer_spec, Write, CONVERT_FLAG, DEPTH_KIT_ITEM};
use mw_mod_player::{Intent, Op, PlayerDomain, PlayerStage};
use mw_runtime::action::{Domain, Ledger, ResKey};
use mw_session::PlayerId;
use mw_world::{ChunkPos, CHUNK_SIZE};

/// 主手拿加深件点抽屉柜时给出计划；不是这种情形、装满了或没有开锁权返回 `None`。
pub(in crate::authority) fn plan_use(
    block_names: &[String],
    views: &BaseViews<'_>,
    player: PlayerId,
    creative: bool,
    pos: [i32; 3],
) -> Result<Option<Planned>> {
    let core = views.player.core(player.0).context("player missing")?;
    let active = core.active();
    let kit = active
        .held()
        .is_some_and(|s| views.player.registry().get(s.item).key == DEPTH_KIT_ITEM);
    let name = views
        .terrain
        .block(pos)
        .and_then(|b| block_names.get(b.0 as usize));
    let Some(spec) = name.and_then(|n| drawer_spec(n)).filter(|_| kit) else {
        return Ok(None);
    };
    let locked = views.containers.access(pos);
    if locked.is_some_and(|a| !a.allows(player.0)) {
        return Ok(None);
    }
    // 指令、蓝图或工程单位放下的抽屉柜还没有容器记录，按空柜算。
    let chest = views.containers.chest(pos);
    let word = chest.as_ref().map_or(0, |c| c.cap_word());
    let current = match word & !CONVERT_FLAG {
        0 => spec.cap,
        cap => cap,
    };
    let Some(next) = deepen(spec.cap, current) else {
        return Ok(None);
    };
    let eye = views.eye(player.0).context("player missing")?;
    check_aim(eye, pos, Sight::Block, &|p| views.terrain.solid(p))
        .map_err(|r| anyhow!("rejected: {r:?}"))?;
    let mut stages = BaseStages::default();
    let keyed = chest.map_or_else(|| vec![None; spec.slots], |c| c.keyed());
    let filled = Write::Drawer(next | (word & CONVERT_FLAG), keyed);
    stages.containers.put(pos, filled);
    if !creative {
        let intent = Intent {
            player: player.0,
            expect_rev: None,
            op: Op::TakeSlot {
                slot: u16::try_from(active.selected).context("slot")?,
                key: ResKey::plain(DEPTH_KIT_ITEM.to_owned()),
                count: 1,
            },
        };
        let checked = PlayerDomain::check(views.player, &intent).map_err(|r| anyhow!("{r:?}"))?;
        let mut stage = PlayerStage::default();
        PlayerDomain::apply(views.player, &mut stage, &checked.plan)
            .map_err(|r| anyhow!("{r:?}"))?;
        stages.player = stage;
    }
    let [x, y, z] = pos.map(|v| v.div_euclid(CHUNK_SIZE));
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
