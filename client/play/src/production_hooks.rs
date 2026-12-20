//! 单机世界阶段钩子表：按阶段装配底座钩子、可选工厂钩子、库网钩子与自定义包钩子。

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
    hooks.push(Hook(
        crate::actions::ACTIONS_ID,
        Commands,
        crate::actions::run_hook,
    ));
    #[cfg(feature = "vault")]
    hooks.push(Hook(mw_mod_vault::VAULT_ID, Commands, |p, f, _| {
        let Some(vault) = p.vault.as_mut() else {
            return false;
        };
        vault.apply(f.streamer.world(), f.events);
        f.times.lap("events.vault");
        !f.events.is_empty()
    }));
    hooks.push(Hook(CHESTS_ID, Commands, |p, f, _| {
        f.drops
            .extend(p.base.chests.on_events(f.streamer.world(), f.events));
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
        let broken = f.physics(&mut p.actions.terrain, f.terrain_events, t);
        f.drops.extend(broken);
        f.times.lap("fall");
        !f.events.is_empty()
    }));
    hooks.push(Hook(FURNACES_ID, Sim, |p, f, t| {
        let changed = p
            .base
            .furnaces
            .step(&p.base.items, &p.base.recipes, t.to - t.from);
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
    hooks.push(Hook(mw_mod_vault::VAULT_ID, PostSim, |p, f, _| {
        let Some(vault) = p.vault.as_mut() else {
            return false;
        };
        let Some(mut s) = f.survival.take() else {
            f.times.lap("disks");
            return false;
        };
        let notice = f.disk_round(vault, &mut s, f.action, f.target, f.pressed);
        let changed = notice.is_some();
        f.notices.extend(notice);
        f.survival = Some(s);
        f.times.lap("disks");
        changed
    }));
    hooks.push(Hook(DROPS_ID, PostSim, |p, f, _| {
        if let Some(s) = f.survival.as_ref() {
            let drops = std::mem::take(&mut f.drops);
            f.drops = if s.mode == Mode::Creative {
                crate::creative::discard_items(drops)
            } else {
                p.base.loose.drop_from_machines(s.items, drops)
            };
        }
        let active = p.base.loose.all().iter().next().is_some();
        p.base.loose.step(
            f.streamer.world(),
            f.registry,
            f.dt,
            f.eye,
            f.survival.as_mut(),
        );
        f.times.lap("loose");
        active
    }));
    hooks
}

#[cfg(feature = "factory")]
fn push_factory_hooks(hooks: &mut Vec<Hook<PlayState>>) {
    use Stage::*;
    hooks.push(Hook(mw_mod_logistics::LOGISTICS_ID, Commands, |p, f, _| {
        let Some(factory) = p.factory.as_mut() else {
            return false;
        };
        let world = f.streamer.world();
        factory.conduits.on_events(world, f.events);
        f.times.lap("conduits");
        let tank_drops = factory.tanks.on_events(world, f.events);
        f.drops
            .extend(crate::factory_state::into_base_drops(tank_drops));
        !f.events.is_empty()
    }));
    hooks.push(Hook(mw_mod_power::BLOCK_POWER_ID, Commands, |p, f, _| {
        let Some(factory) = p.factory.as_mut() else {
            return false;
        };
        // 纯石头屋顶和已清空的线路区块也会改变供电。
        let drops = factory.industry.apply(f.streamer.world(), f.terrain_events);
        f.drops.extend(crate::factory_state::into_base_drops(drops));
        f.times.lap("events.machines");
        !f.terrain_events.is_empty()
    }));
    hooks.push(Hook(mw_mod_structure::STRUCTURE_ID, PreSim, |p, f, _| {
        let Some(factory) = p.factory.as_mut() else {
            return false;
        };
        factory.structures.apply(f.streamer.world(), f.events)
    }));
    hooks.push(Hook(mw_mod_machine::MACHINE_ID, PreSim, |p, f, _| {
        let Some(factory) = p.factory.as_mut() else {
            return false;
        };
        let structures = &factory.structures;
        factory.thermal.apply_formed(
            &mut factory.industry.shop.factory,
            f.streamer.world(),
            f.events,
            |pos| structures.formed_info(pos),
        );
        let spilled = factory.thermal.take_dropped();
        f.drops
            .extend(crate::factory_state::into_base_drops(spilled));
        !f.events.is_empty()
    }));
    hooks.push(Hook(mw_mod_logistics::LOGISTICS_ID, PreSim, |p, f, _| {
        let Some(factory) = p.factory.as_mut() else {
            return false;
        };
        f.times.lap("events.thermal");
        let back = factory.industry.run_pipes_with_chests(
            f.streamer.world(),
            &mut factory.conduits,
            &mut crate::factory_state::ChestsAdapter(&mut p.base.chests),
            &mut factory.tanks,
            f.events,
        );
        let changed = !back.is_empty();
        f.drops.extend(crate::factory_state::into_base_drops(back));
        f.times.lap("events");
        changed
    }));
    hooks.push(Hook(mw_mod_fluidfield::FLUIDFIELD_ID, PreSim, |p, _, t| {
        p.factory
            .as_ref()
            .and_then(|f| f.industry.wells.as_ref())
            .is_some_and(|w| w.settle_to(t.to))
    }));
    hooks.push(Hook(mw_mod_machine::MACHINE_ID, Sim, |p, f, t| {
        let Some(factory) = p.factory.as_mut() else {
            return false;
        };
        factory.thermal.relink(&factory.industry.shop.factory);
        let phase = f.times.substeps();
        if let Err(e) =
            factory
                .industry
                .shop
                .advance_scheduled(t.to - t.from, f.industry_pool, phase)
        {
            eprintln!("工场推进失败：{e}");
        }
        factory.thermal.step_racks(t.to);
        f.times.lap("industry");
        t.to != t.from || !f.events.is_empty()
    }));
}
