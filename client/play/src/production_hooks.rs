//! 单机世界阶段钩子表：按阶段装配底座钩子、可选工厂钩子、库网钩子与自定义包钩子。

#[cfg(feature = "factory")]
pub(crate) mod beat;

use crate::base_state::{CHESTS_ID, FURNACES_ID};
use crate::pack::PACKS_ID;
use crate::production::PlayState;
use crate::survival::Mode;
use mw_mod_drops::DROPS_ID;
use mw_runtime::local::Hook;
use mw_runtime::Stage;

/// 构造 [`PlayState`] 的阶段回调表。关闭特性时对应钩子不参与编译。
pub(crate) fn build_hooks() -> Vec<Hook<PlayState>> {
    use Stage::*;
    let mut hooks: Vec<Hook<PlayState>> = Vec::new();
    // 玩家动作先于其他阶段回调：挖放、拾取、背包与箱包都在这里提交，
    // 之后的方块事件钩子看到的是已提交的世界。
    hooks.push(Hook(crate::actions::ACTIONS_ID, Commands, |p, f, t| {
        crate::actions::run_hook(p, f, t)
    }));
    #[cfg(feature = "vault")]
    hooks.push(Hook(mw_mod_vault::VAULT_ID, Commands, |p, f, _| {
        let Some(vault) = p.vault.as_mut() else {
            return false;
        };
        vault.apply(f.streamer.world(), f.events, f.terrain_events);
        vault.sync_cuts(f.streamer.world_mut());
        f.times.lap("events.vault");
        !f.events.is_empty()
    }));
    hooks.push(Hook(CHESTS_ID, Commands, |p, f, _| {
        f.drops
            .extend(p.base.chests.on_events(f.streamer.world(), f.events));
        crate::disposal::on_events(&mut p.base.disposals, f.registry, f.events);
        crate::hopper::on_events(&mut p.base, f.streamer.world(), f.registry, f.events);
        f.times.lap("events.containers");
        !f.events.is_empty()
    }));
    hooks.push(Hook(FURNACES_ID, Commands, |p, f, _| {
        f.drops
            .extend(p.base.furnaces.on_events(f.streamer.world(), f.events));
        f.times.lap("events.furnaces");
        !f.events.is_empty()
    }));
    #[cfg(feature = "factory")]
    push_factory_hooks(&mut hooks);
    hooks.push(Hook("base:terrain", PreSim, |p, f, t| {
        // 爆炸与物理轮流推进，炸开的格子下一帧以方块事件回到其他各域。
        let (broken, blown) = f.physics(&mut p.actions.terrain, &p.base.items, f.terrain_events, t);
        f.drops.extend(broken);
        f.times.lap("fall");
        blown || !f.events.is_empty()
    }));
    hooks.push(Hook(FURNACES_ID, Sim, |p, f, t| {
        let world = f.streamer.world();
        let changed = crate::hopper::advance(&mut p.base, world, f.registry, (t.from, t.to));
        f.times.lap("furnaces");
        changed
    }));
    hooks.push(Hook(PACKS_ID, Sim, |p, f, t| {
        let mut dirty = false;
        let world = f.streamer.world_mut();
        for pack in &mut p.packs {
            dirty |= pack.step(Sim, world, f.terrain_events, t);
        }
        dirty
    }));
    #[cfg(feature = "vault")]
    hooks.push(Hook(mw_mod_vault::VAULT_ID, PostSim, |p, f, t| {
        let Some(vault) = p.vault.as_mut() else {
            return false;
        };
        // 订单按游戏时间推进；创造模式也照常生产。
        let world = f.streamer.world();
        let factory = p.factory.as_mut();
        vault.tick_orders(factory, world, &p.base.items, t.to - t.from);
        f.times.lap("orders");
        let items = p.base.items.clone();
        let mut local = crate::hopper::Local {
            base: &mut p.base,
            world,
            registry: f.registry,
            at_ms: 0,
        };
        let tanks = p.factory.as_mut().map(|state| (state, world));
        let moved = vault.tick_ports(&mut local, &items, t.to - t.from, tanks);
        f.times.lap("ports");
        let Some(mut s) = f.survival.take() else {
            f.times.lap("disks");
            return moved;
        };
        let tanks = p.factory.as_mut();
        let notice = f.disk_round(vault, tanks, &mut s, f.action, f.target, f.pressed);
        let changed = moved || notice.is_some();
        f.notices.extend(notice);
        f.survival = Some(s);
        f.times.lap("disks");
        changed
    }));
    hooks.push(Hook(DROPS_ID, PostSim, |p, f, _t| {
        f.drops = p
            .settled
            .stow(&mut p.base.chests, std::mem::take(&mut f.drops));
        p.settled.landed();
        if let Some(s) = f.survival.as_ref() {
            p.settled.creative = s.mode == Mode::Creative;
            let drops = std::mem::take(&mut f.drops);
            f.drops = if s.mode == Mode::Creative {
                crate::creative::discard_items(drops)
            } else {
                p.base.loose.drop_from_machines(s.items, drops)
            };
        }
        f.drops.extend(p.settled.take_spilled());
        let active = p.base.loose.all().iter().next().is_some();
        #[cfg(feature = "factory")]
        if f.vacuum_enabled && crate::actions::vacuum::advance(p, f, _t) {
            f.times.lap("loose");
            return active;
        }
        p.base.loose.step(
            crate::loose_ground::Ground {
                world: f.streamer.world(),
                reg: f.registry,
                physics: f.phys_registry,
            },
            f.dt,
            f.eye,
            f.sim_range,
            f.survival.as_mut(),
        );
        f.times.lap("loose");
        active
    }));
    // 普通物理帧不应使箱子视图失效，只标记真正入箱的那一帧。
    #[cfg(feature = "factory")]
    hooks.push(Hook(CHESTS_ID, PostSim, |_, f, _| f.vacuum_changed));
    hooks
}

#[cfg(feature = "factory")]
fn push_factory_hooks(hooks: &mut Vec<Hook<PlayState>>) {
    use mw_world::BlockRegistry;
    use Stage::*;
    // 世界事件一次交给工厂：管线标签、储罐、机器入账、结构成形、热力与管线重建，
    // 顺序由 `FactoryState::on_events_with_chests` 保证；箱子钩子已在前面提交。
    hooks.push(Hook(mw_mod_machine::MACHINE_ID, Commands, |p, f, _| {
        let (device, all) = p.settled.unseen(f.events, f.terrain_events);
        let back = p.factory_events(f.streamer.world(), f.registry, device, all);
        let changed = !back.is_empty();
        f.drops.extend(back);
        f.times.lap("events");
        changed || !f.events.is_empty() || !f.terrain_events.is_empty()
    }));
    // 下面三个只登记模块编号：状态访问（`edit`）、停用与写入声明都按编号找模块，
    // 实际工作由上面的机器钩子经 `FactoryState` 完成。
    for id in [
        mw_mod_power::BLOCK_POWER_ID,
        mw_mod_logistics::LOGISTICS_ID,
        mw_mod_structure::STRUCTURE_ID,
    ] {
        hooks.push(Hook(id, Commands, |_, _, _| false));
    }
    hooks.push(Hook(mw_mod_fluidfield::FLUIDFIELD_ID, PreSim, |p, _, t| {
        let Some((_, first)) = p.beat.stops(t).and_then(|mut s| s.next()) else {
            return false;
        };
        p.factory
            .as_ref()
            .and_then(|f| f.industry.wells.as_ref())
            .is_some_and(|w| w.settle_to(first))
    }));
    hooks.push(Hook(mw_mod_machine::MACHINE_ID, Sim, |p, f, t| {
        let Some(factory) = p.factory.as_mut() else {
            return false;
        };
        let mut changed = !f.events.is_empty();
        for (ms, _) in p.beat.take(t).into_iter().flatten() {
            let phase = f.times.substeps();
            if let Err(e) = factory.advance_scheduled(ms, f.industry_pool, phase) {
                eprintln!("工场推进失败：{e}");
            }
            let crafted = factory.craft_sites(
                f.streamer.world(),
                &mut crate::factory_state::ChestsAdapter {
                    chests: &mut p.base.chests,
                    ports: p.base.locks.ports().clone(),
                    vacuum: f.registry.lookup(mw_factory_host::VACUUM_BLOCK),
                    furnaces: Some(&mut p.base.furnaces),
                },
            );
            // 设备部件按成形与运转状态换外观，写进世界后的方块事件下一刻喂回工厂。
            let edits = factory.take_block_edits(f.streamer.world());
            changed |= ms > 0 || crafted > 0 || !edits.is_empty();
            for (pos, block) in edits {
                f.streamer.world_mut().set_block(pos, block);
            }
        }
        // 成形结构的外壳合并成整板画；结构散了就撤回逐格画法。
        if let Some(models) = p.models.as_mut() {
            let structures = &factory.structures;
            let touched = models.sync(structures.changes(), || structures.formed_cells());
            f.streamer.remesh(touched);
        }
        f.times.lap("industry");
        changed
    }));
}
