//! `base:actions` 钩子：逐条取请求，核对、提交，把结果交回帧。

use super::bridge::{close_players, open_boxes, open_players, sync_box};
use super::snapshot::{face_offset, Aim, TerrainSnap};
use super::writer::WorldWriter;
use super::{pickup, Action, ActionHost, ActionResult, Req, SpecTable, Tag, LOCAL_PLAYER};
use crate::production::{Frame, PlayState};
use mw_actions::base::{commit, run_base, BaseHosts, BaseStages, BaseViews};
use mw_actions::Request;
use mw_mod_containers::Containers;
use mw_mod_player::PlayersState;
use mw_runtime::action::Reject;
use mw_runtime::local::Interval;
use mw_world::{body::home_of, BlockPos};
use std::sync::Arc;

/// 阶段钩子。没有请求时什么都不做，也不改修订。
pub(crate) fn run_hook(p: &mut PlayState, f: &mut Frame<'_>, t: Interval) -> bool {
    let mut queue = std::mem::take(&mut f.requests);
    queue.splice(0..0, std::mem::take(&mut p.actions.pending));
    if f.survival.is_some() {
        queue.extend(pickup::scan(p.base.loose.all(), f.eye));
        if let Some((loc, eye)) = &f.rider {
            queue.extend(pickup::scan_in(p.base.loose.all(), loc, *eye));
        }
    }
    if queue.is_empty() {
        return false;
    }
    let mut seq = 0u64;
    let Some(s) = f.survival.as_mut() else {
        for req in queue {
            let res = finish(&mut p.actions, req, Err(Reject::Missing), Vec::new());
            f.results.extend(res);
        }
        return true;
    };
    let items = p.base.items.clone();
    let Some(mut players) = open_players(s, &items, f.eye.into()) else {
        for req in queue {
            let res = finish(
                &mut p.actions,
                req,
                Err(Reject::Invalid("物品表不一致")),
                Vec::new(),
            );
            f.results.extend(res);
        }
        return true;
    };
    players.set_recipes(p.base.recipes.clone());
    let specs = p
        .actions
        .specs
        .get_or_insert_with(|| Arc::new(SpecTable::build(f.registry, &p.base.items, f.bindings)))
        .clone();
    let mut changed_any = false;
    for req in queue {
        seq += 1;
        let (out, changed) = match exec(p, f, &mut players, &specs, &req, seq, t.to) {
            Ok((done, changed)) => (Ok(done), changed),
            Err(e) => (Err(e), Vec::new()),
        };
        changed_any |= out.is_ok();
        f.results.extend(finish(&mut p.actions, req, out, changed));
    }
    if let Some(s) = f.survival.as_mut() {
        if !close_players(&players, &items, s) {
            eprintln!("动作钩子：背包写回失败，物品表不一致");
        }
        // 升级槽的增容核会改全局堆叠倍数，写回后与背包对齐。
        s.items.set_stack_factor(s.inv.stack_factor(s.items));
    }
    changed_any
}

/// 记一条结果。自动拾取只在通过时留痕，免得背包满时每帧刷一条拒绝。
fn finish(
    host: &mut ActionHost,
    req: Req,
    outcome: Result<Done, Reject>,
    changed: Vec<BlockPos>,
) -> Option<ActionResult> {
    if req.tag == Tag::Auto && outcome.is_err() {
        return None;
    }
    host.next_op += 1;
    let (outcome, handoff) = match outcome {
        Ok((bytes, handoff)) => (Ok(bytes), handoff),
        Err(e) => (Err(e), None),
    };
    Some(ActionResult {
        op: host.next_op,
        action: req.action,
        outcome,
        handoff,
        tag: req.tag,
        changed,
    })
}

pub(super) type Done = (Vec<u8>, Option<mw_actions::HandoffKind>);

/// 一条请求：快照、核对、按操作表提交。通过则同时返回被改写的方块坐标。
fn exec(
    p: &mut PlayState,
    f: &mut Frame<'_>,
    players: &mut PlayersState,
    specs: &Arc<SpecTable>,
    req: &Req,
    seq: u64,
    now_ms: u64,
) -> Result<(Done, Vec<BlockPos>), Reject> {
    let action = req.action;
    if let Some(done) = super::aboard::exec(p, f, players, specs, action, (seq, now_ms)) {
        return done.map(|d| (d, Vec::new()));
    }
    let eye = f.eye;
    let center = [
        eye.x.floor() as i32,
        eye.y.floor() as i32,
        eye.z.floor() as i32,
    ];
    let items = p.base.items.clone();
    let world = f.streamer.world_mut();
    let aim = match action {
        Action::Break { pos, .. } | Action::Container { pos, .. } => Some(Aim::Block(pos)),
        Action::UseBlock { pos, face, .. } => {
            let at = face_offset(pos, face).ok_or(Reject::Invalid("面编号无效"))?;
            Some(Aim::place(eye.to_array(), at))
        }
        _ => None,
    };
    let snap = match aim {
        Some(Aim::Block(pos)) if matches!(action, Action::Container { .. }) => {
            TerrainSnap::container(world, specs.clone(), pos)
        }
        Some(aim) => {
            let (reg, state) = (f.registry, &p.actions.terrain);
            let mut snap = TerrainSnap::capture(world, reg, specs.clone(), state, center, aim);
            let whole = match (aim, req.tag) {
                (Aim::Block(p), _) => home_of(world, reg, BlockPos::new(p[0], p[1], p[2])),
                (_, Tag::Place { at, block, .. }) => Some((at, block)),
                _ => None,
            };
            if let Some(whole) = whole {
                snap.add_body(world, reg, state, whole);
            }
            snap
        }
        None => TerrainSnap::empty(specs.clone()),
    };
    let (box_pos, create) = match action {
        Action::Break { pos, .. } => (Some(pos), false),
        Action::Container { op, .. }
            if (mw_actions::base::locks::INSTALL..=mw_actions::base::locks::UNINSTALL)
                .contains(&op.kind) =>
        {
            (None, false)
        }
        Action::Container { pos, .. } => (Some(pos), true),
        _ => (None, false),
    };
    let (mut boxes, shared) = match box_pos {
        Some(pos) => {
            let at = BlockPos::new(pos[0], pos[1], pos[2]);
            open_boxes(
                (&mut p.base.chests, &mut p.base.furnaces),
                world,
                &items,
                (at, pos),
                create,
            )
        }
        None => (Containers::new(items.clone()), None),
    };
    if let Some(pos) = box_pos {
        boxes.disposals.set(pos, p.base.disposals.get(pos).cloned());
    }
    let request = Request {
        player: LOCAL_PLAYER,
        op: p.actions.next_op + 1,
        now_ms,
        seq,
        action,
        expect: Vec::new(),
    };
    let creative = players
        .core(LOCAL_PLAYER)
        .is_some_and(|c| c.mode == mw_mod_player::Mode::Creative);
    let xp_before =
        super::enchant_xp::capture_xp(action, creative, world, f.registry, &boxes, players);
    // 单机容器视图只装一个箱子。权限表在动作期间整体借出，避免复制名单。
    std::mem::swap(&mut boxes.locks, &mut p.base.locks);
    let outcome = {
        #[cfg(feature = "factory")]
        let rules = super::place_rules::rules(p.factory.as_ref());
        #[cfg(feature = "factory")]
        let gate = rules.as_ref();
        #[cfg(not(feature = "factory"))]
        let gate = mw_runtime::action::OpenGate;
        let views = BaseViews {
            player: &*players,
            terrain: &snap,
            containers: &boxes,
            drops: p.base.loose.all(),
            gate: &gate,
        };
        match run_base(&views, &request) {
            Ok(out) => out,
            Err(e) => {
                std::mem::swap(&mut boxes.locks, &mut p.base.locks);
                return Err(e);
            }
        }
    };
    let kind = action.kind();
    let BaseStages {
        player,
        terrain,
        containers,
        drops,
    } = outcome.stages;
    // 容器先于地形：世界的编辑检查读单机箱子，清空要先落到箱子上。
    let first = BaseStages {
        containers,
        ..BaseStages::default()
    };
    let rest = BaseStages {
        player,
        terrain,
        drops,
        ..BaseStages::default()
    };
    let reg = f.registry;
    let mut writer = WorldWriter {
        world,
        reg,
        refused: 0,
    };
    for (stage, sync) in [(first, true), (rest, false)] {
        let mut hosts = BaseHosts {
            players: &mut *players,
            terrain_store: &mut writer,
            terrain: &mut p.actions.terrain,
            containers: &mut boxes,
            drops: p.base.loose.drops_mut(),
        };
        commit(stage, kind, &mut hosts, now_ms);
        if let (true, Some(shared), Some(pos)) = (sync, &shared, box_pos) {
            sync_box(&boxes, shared, BlockPos::new(pos[0], pos[1], pos[2]));
        }
    }
    if let Some(pos) = box_pos {
        p.base.disposals.set(pos, boxes.disposals.get(pos).cloned());
    }
    std::mem::swap(&mut boxes.locks, &mut p.base.locks);
    if writer.refused > 0 {
        eprintln!("动作钩子：世界拒绝了 {} 格已核对的写入", writer.refused);
    }
    let changed = p
        .actions
        .terrain
        .take_changes()
        .into_iter()
        .map(|c| BlockPos::new(c.pos[0], c.pos[1], c.pos[2]))
        .collect::<Vec<_>>();
    super::enchant_xp::settle_xp(
        p,
        action,
        xp_before,
        &changed,
        (f.registry, world),
        (&boxes, players),
    );
    Ok(((outcome.output, outcome.handoff), changed))
}
