//! 服务端的钓鱼：记着每个玩家抛出去的线，咬钩时私下提醒，提竿时发渔获。
//! 时间规则在 `mw_sandbox::fishing`，与单机同一份。线不落盘，停服即作废。

use super::command::{AuthorityCommand, CommandReceipt};
use super::exec_act::Planned;
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, Context, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_actions::Outcome;
use mw_mod_player::{Intent, Op, PlayerDomain, PlayerStage};
use mw_runtime::action::{Domain, Ledger, ResKey};
use mw_sandbox::fishing::{Line, CATCH_ITEM, ROD_ITEM};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{ChunkPos, CHUNK_SIZE};
use mw_worldgen::dimension::{derive_seed, DimensionId};
use std::collections::BTreeMap;

struct Cast {
    line: Line,
    told: bool,
}

/// 抛出的线，外加世界种子（渔获时机和遗迹宝箱内容都从它推出）。
pub(super) struct Angling {
    seed: i64,
    /// 主世界钉的是默认地形时才有遗迹。
    ruins: bool,
    casts: BTreeMap<u64, Cast>,
}

impl Angling {
    pub(super) fn new(seed: i64, ruins: bool) -> Self {
        Self {
            seed,
            ruins,
            casts: BTreeMap::new(),
        }
    }

    /// 某个维度生成地形用的种子。
    pub(super) fn dim_seed(&self, dim: &DimensionId) -> i64 {
        if *dim == DimensionId::main() {
            self.seed
        } else {
            derive_seed(self.seed, dim)
        }
    }

    pub(super) fn has_home_ruins(&self, dim: &DimensionId) -> bool {
        self.ruins && *dim == DimensionId::main()
    }

    fn cast(&mut self, player: PlayerId, now: u64) {
        let roll = mw_worldgen::hash::hash3(self.seed, 0xF15, player.0 as i64, now as i64, 0);
        let line = Line::new(roll, now);
        self.casts.insert(player.0, Cast { line, told: false });
    }
}

/// 被这里接手的右键：只回个话，或要提交一份改动。
pub(super) enum Used {
    Quiet(CommandReceipt),
    Commit(Box<Planned>),
}

impl Used {
    pub(super) fn finish(
        self,
        st: &mut AuthorityState,
        who: (PlayerId, OpId, u64, Digest),
        cmd: &AuthorityCommand,
    ) -> Result<CommandReceipt> {
        match self {
            Used::Quiet(receipt) => Ok(receipt),
            Used::Commit(p) => super::exec_act_commit::commit(st, who, cmd, *p),
        }
    }
}

/// 舀水倒水、抽屉加深件、篝火认矿、档案柜与指南针、封存宝箱、取芯和钓鱼这几种右键；其余返回 `None`。
pub(super) fn hook(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    (pos, face): ([i32; 3], u8),
    expect_rev: u64,
) -> Result<Option<Used>> {
    if let Some(p) = super::hand_use::bucket::plan_use(st, views, player, (pos, face), expect_rev)?
    {
        return Ok(Some(Used::Commit(Box::new(p))));
    }
    if let Some(used) = super::ruin_sense::plan_use(st, views, player, pos)? {
        return Ok(Some(used));
    }
    if let Some(used) = super::factory::wand::plan_use(st, views, player, pos)? {
        return Ok(Some(used));
    }
    if let Some(used) = super::hand_use::campfire::plan_use(st, views, player, pos)? {
        return Ok(Some(used));
    }
    let creative = st.creative(player);
    if let Some(p) =
        super::hand_use::drawer::plan_use(&st.block_names, views, player, creative, pos)?
    {
        return Ok(Some(Used::Commit(Box::new(p))));
    }
    if let Some(used) = super::vault_tools::plan_use(st, views, player, pos)? {
        return Ok(Some(used));
    }
    if let Some(p) = super::treasure::plan_use(st, views, player, pos, expect_rev)? {
        return Ok(Some(Used::Commit(Box::new(p))));
    }
    if let Some(p) = super::core_sample::plan_use(st, views, player, pos, expect_rev)? {
        return Ok(Some(Used::Commit(Box::new(p))));
    }
    plan_use(st, views, player, pos)
}

/// 手持鱼竿点在水上时接手。
fn plan_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [i32; 3],
) -> Result<Option<Used>> {
    let core = views.player.core(player.0).context("player missing")?;
    let holding = core
        .active()
        .held()
        .is_some_and(|s| views.player.registry().get(s.item).key == ROD_ITEM);
    let water = views
        .terrain
        .block(pos)
        .and_then(|b| st.block_names.get(b.0 as usize))
        .is_some_and(|n| n == "base:water");
    if !holding || !water {
        return Ok(None);
    }
    let now = st.world.now_ms();
    let [x, y, z] = pos.map(|v| v.div_euclid(CHUNK_SIZE));
    let chunk = ChunkPos::new(x, y, z);
    let (revision, placements) = {
        let (revision, t) = st
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("terrain unavailable")?;
        (revision, t.placements)
    };
    let quiet = Used::Quiet(CommandReceipt {
        chunk,
        revision,
        placements,
    });
    let Some(cast) = st.angling.casts.remove(&player.0) else {
        st.angling.cast(player, now);
        st.chat.tell(player, "抛竿了，等鱼咬钩。".into())?;
        return Ok(Some(quiet));
    };
    if !cast.line.biting(now) {
        st.chat.tell(player, "收竿了，什么也没钓到。".into())?;
        return Ok(Some(quiet));
    }
    let intent = Intent {
        player: player.0,
        expect_rev: None,
        op: Op::Give {
            key: ResKey::plain(CATCH_ITEM.to_owned()),
            count: 1,
        },
    };
    let checked = PlayerDomain::check(views.player, &intent).map_err(|r| anyhow!("{r:?}"))?;
    let mut stage = PlayerStage::default();
    PlayerDomain::apply(views.player, &mut stage, &checked.plan).map_err(|r| anyhow!("{r:?}"))?;
    let stages = BaseStages {
        player: stage,
        ..BaseStages::default()
    };
    st.chat.tell(player, "钓到一条生鱼！".into())?;
    Ok(Some(Used::Commit(Box::new(Planned {
        outcome: Outcome {
            stages,
            ledger: Ledger::default(),
            pins: Vec::new(),
            touched: Vec::new(),
            output: Vec::new(),
            handoff: None,
        },
        chunk,
    }))))
}

impl AuthorityState {
    /// 每个模拟刻：到点提醒咬钩，错过的换下一口，下线的收线。
    pub(super) fn tick_fishing(&mut self) {
        if self.angling.casts.is_empty() {
            return;
        }
        let now = self.world.now_ms();
        let online = self.online_players();
        let angling = &mut self.angling;
        angling.casts.retain(|p, _| online.contains(p));
        let mut biting = Vec::new();
        let mut missed = Vec::new();
        for (&p, cast) in &mut angling.casts {
            if cast.line.missed(now) {
                missed.push(p);
            } else if cast.line.biting(now) && !cast.told {
                cast.told = true;
                biting.push(p);
            }
        }
        for p in missed {
            angling.cast(PlayerId(p), now);
        }
        for p in biting {
            if let Err(e) = self
                .chat
                .tell(PlayerId(p), "有鱼咬钩了，快右键提竿！".into())
            {
                eprintln!("mw-network: fishing notice for player {p} skipped: {e:#}");
            }
        }
    }
}
