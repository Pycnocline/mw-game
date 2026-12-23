//! 服务端取芯：规则与单机同在 `mw-factory-host`，这里只核对触达并把样本记进背包。

use super::exec_act::Planned;
use super::state::AuthorityState;
use anyhow::{anyhow, bail, Context, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_actions::reach::{check_aim_within, Sight};
use mw_actions::Outcome;
use mw_factory_host::{core_sample, CORE_SAMPLE_COUNT};
use mw_mod_player::{Intent, Op, PlayerDomain, PlayerStage};
use mw_runtime::action::{Domain, Ledger, ResKey};
use mw_session::PlayerId;
use mw_world::{ChunkPos, CHUNK_SIZE};

/// 手持取芯钻点矿根时接手；其余返回 `None`。
pub(super) fn plan_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [i32; 3],
    expect_rev: u64,
) -> Result<Option<Planned>> {
    let core = views.player.core(player.0).context("player missing")?;
    let Some(held) = core.active().held() else {
        return Ok(None);
    };
    let Some(key) = views
        .terrain
        .block(pos)
        .and_then(|b| st.block_names.get(b.0 as usize))
        .and_then(|name| core_sample(&views.player.registry().get(held.item).key, name))
    else {
        return Ok(None);
    };
    let eye = views.eye(player.0).context("player missing")?;
    let boxes = |p: [i32; 3]| {
        if views.terrain.solid(p) {
            vec![mw_world::state::Aabb::FULL]
        } else {
            Vec::new()
        }
    };
    check_aim_within(views.reach(player.0), eye, pos, Sight::Block, &boxes)
        .map_err(|r| anyhow!("rejected: {r:?}"))?;
    let [x, y, z] = pos.map(|v| v.div_euclid(CHUNK_SIZE));
    if expect_rev != 0 && views.terrain.chunk_rev([x, y, z]) != Some(expect_rev) {
        bail!("stale chunk revision");
    }
    let intent = Intent {
        player: player.0,
        expect_rev: None,
        op: Op::Give {
            key: ResKey::plain(key),
            count: CORE_SAMPLE_COUNT,
        },
    };
    let checked = PlayerDomain::check(views.player, &intent).map_err(|r| anyhow!("{r:?}"))?;
    let mut stage = PlayerStage::default();
    PlayerDomain::apply(views.player, &mut stage, &checked.plan).map_err(|r| anyhow!("{r:?}"))?;
    st.chat.tell(player, "取到区域样本。".into())?;
    Ok(Some(Planned {
        outcome: Outcome {
            stages: BaseStages {
                player: stage,
                ..BaseStages::default()
            },
            ledger: Ledger::default(),
            pins: Vec::new(),
            touched: Vec::new(),
            output: Vec::new(),
            handoff: None,
        },
        chunk: ChunkPos::new(x, y, z),
    }))
}
