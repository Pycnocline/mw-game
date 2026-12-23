//! 单机吸物箱。按绝对游戏时钟切开物理步，同一拍内同一只箱子只借入、写回一次。

use super::{SpecTable, TerrainSnap};
use crate::base_state::BaseState;
use crate::production::{Frame, PlayState};
use mw_actions::base::BaseViews;
use mw_actions::vacuum::{commit_vacuum, run_vacuum, VacuumRequest};
use mw_factory_host::{VacuumCandidate, VACUUM_BLOCK};
use mw_mod_containers::{Chest, Containers};
use mw_mod_player::PlayersState;
use mw_runtime::local::Interval;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, World};
use std::sync::Arc;

/// 与箱子或物流模块一起停用，避免越过宿主的模块开关。
pub(crate) fn enabled(host: &crate::host::Host) -> bool {
    host.state().factory.is_some()
        && host.revision(crate::base_state::CHESTS_ID).is_some()
        && host.revision(mw_mod_logistics::LOGISTICS_ID).is_some()
        && host.revision(mw_mod_machine::MACHINE_ID).is_some()
}

// 一拍正好 32 步，1/64 秒可精确表示。用绝对刻度差保留跨帧、跨存档的不足一步时间。
fn tick(ms: u64) -> u64 {
    (u128::from(ms) * 64 / 1000) as u64
}

/// 没有吸物箱时交还原来的帧推进。掉落已清空时，一次越过后续空拍。
pub(crate) fn advance(p: &mut PlayState, f: &mut Frame<'_>, time: Interval) -> bool {
    let Some(factory) = p.factory.as_mut() else {
        return false;
    };
    let site = &mut factory.vacuum;
    if site.next_due_ms().is_none() {
        return false;
    }
    // 停放维度不做空间模拟，重返时不能用现在的掉落补算停放期。
    site.skip_to(time.from);
    let mut from = time.from;
    while from < time.to {
        if p.base.loose.all().iter().next().is_none() {
            site.skip_to(time.to);
            break;
        }
        let due = site.next_due_ms().filter(|&t| t <= time.to);
        let to = due.unwrap_or(time.to);
        for _ in tick(from)..tick(to) {
            p.base.loose.step(
                crate::loose_ground::Ground {
                    world: f.streamer.world(),
                    reg: f.registry,
                    physics: f.phys_registry,
                },
                1. / 64.,
                f.eye,
                f.sim_range,
                f.survival.as_mut(),
            );
        }
        if due.is_some() {
            let drops = p
                .base
                .loose
                .all()
                .iter()
                .filter(|d| d.delay <= 0. && p.base.loose.all().is_overworld(d.id))
                .map(|d| (d.id, d.pos));
            let requests = site.candidates(to, drops);
            if !requests.is_empty() {
                f.vacuum_changed |= absorb(&mut p.base, f.streamer.world(), f.registry, &requests);
            }
        }
        from = to;
    }
    true
}

fn absorb(
    base: &mut BaseState,
    world: &World,
    registry: &dyn BlockRegistry,
    requests: &[VacuumCandidate],
) -> bool {
    let Some(block) = registry.lookup(VACUUM_BLOCK) else {
        return false;
    };
    let mut changed = false;
    // 系统动作只读掉落与容器。不复制本机背包，不拍摄玩家周围的方块。
    let players = PlayersState::new(base.items.clone());
    let terrain = TerrainSnap::empty(Arc::new(SpecTable::default()));
    for group in requests.chunk_by(|a, b| a.chest == b.chest && a.now_ms == b.now_ms) {
        let at = group[0].chest;
        let pos = BlockPos::new(at[0], at[1], at[2]);
        // 玩家动作可在本帧刚拆掉箱子，方块变化事件要到下一帧才分派。
        if world.block(pos).is_some_and(|id| id != block) {
            continue;
        }
        let Some(shared) = base.chests.chest_at(world, pos) else {
            continue;
        };
        // 保持共享箱子的写锁，窗口和管网只能看到整批提交前或提交后的内容。
        let mut chest = shared.write().unwrap_or_else(|e| e.into_inner());
        if chest
            .slots()
            .iter()
            .all(|s| s.is_some_and(|x| x.count >= base.items.max_stack(x.item)))
        {
            continue;
        }
        let mut boxes = Containers::new(base.items.clone());
        boxes.insert(
            at,
            Chest::from_slots(chest.slots().to_vec(), base.items.clone()),
        );
        let first = &group[0];
        let mut request = VacuumRequest {
            chest: at,
            drop_id: first.drop_id,
            pulse: first.pulse,
            now_ms: first.now_ms,
            range: first.range,
            allow: first.allow.as_deref().map(<[_]>::to_vec),
            expect: Vec::new(),
        };
        for item in group {
            request.drop_id = item.drop_id;
            let views = BaseViews {
                player: &players,
                terrain: &terrain,
                containers: &boxes,
                drops: base.loose.all(),
                gate: &mw_runtime::action::OpenGate,
            };
            if let Ok(done) = run_vacuum(&views, &request) {
                commit_vacuum(
                    done.stages,
                    base.loose.drops_mut(),
                    &mut boxes,
                    request.now_ms,
                );
            }
        }
        if boxes.revision(at) > 0 {
            chest
                .slots
                .copy_from_slice(boxes.get(at).expect("吸取不会移除箱子").slots());
            changed = true;
        }
    }
    changed
}
