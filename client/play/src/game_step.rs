//! 单帧推进：输入门控、饥饿/生命、挖掘放置、区块流与调度钩子。

use crate::game::{FrameOutput, VoxelGame};
use crate::game_interact::StepFrameEnv;
use crate::production::Frame;
use crate::survival::{Hand, Survival};
use glam::IVec3;
use mw_player::{FrameInput, UseAction, WorldView};
use mw_world::{BlockAccess, BlockPos, BlockRegistry};
use std::time::Duration;

fn pos(c: IVec3) -> BlockPos {
    BlockPos::new(c.x, c.y, c.z)
}

impl VoxelGame {
    pub(crate) fn step(
        &mut self,
        input: &FrameInput,
        dt: f32,
        mut survival: Option<&mut Survival<'_>>,
    ) -> (FrameOutput, bool) {
        if self.remote_life.is_some() {
            if !self.remote_ready() {
                return (self.frozen_remote_frame(), true);
            }
            return self.remote_step(input, dt, survival);
        }
        self.times.begin();
        let (elapsed, dt) =
            Duration::try_from_secs_f32(dt).map_or((Duration::ZERO, 0.0), |elapsed| (elapsed, dt));
        let time = self.dim.simulation.preview_interval(elapsed);
        let dt_ms = time.to - time.from;
        let player_ms = u32::try_from(dt_ms).unwrap_or(u32::MAX);
        self.settle_landing();
        self.settle_teleport();
        let mut input = self.gate_input(*input);
        let mut notices = std::mem::take(&mut self.life.pending_notices);
        let mut pack_drops = Vec::new();
        let mut pending_damage = Vec::new();
        let mut hand = Hand::Main;
        let held = match survival.as_deref_mut() {
            Some(s) => {
                if let Some(slot) = input.slot_key.take() {
                    self.player.hotbar.select(slot);
                }
                self.player.hotbar.scroll(std::mem::take(&mut input.scroll));
                s.inv.select(self.player.hotbar.selected());
                s.placing(&self.bindings).map(|(b, h)| {
                    hand = h;
                    b
                })
            }
            None => Some(self.hotbar.blocks[self.player.hotbar.selected()]),
        };
        #[cfg(feature = "factory")]
        let pouch = crate::frequency::use_pouch(&mut input, survival.as_deref());
        input.holds_block = held.is_some();
        self.times.lap("input");
        self.tick_hunger(&mut input, survival.as_deref_mut(), player_ms);
        crate::creative::prepare(&mut input, survival.as_deref());
        self.times.lap("hunger");
        self.wear_effects(survival.as_deref());
        let out = {
            let view = WorldView::new(self.dim.streamer.world(), &*self.registry);
            self.player.update(&view, &input, dt)
        };
        self.times.lap("player");
        let died = self.tick_life(&out.report, survival.as_deref_mut(), player_ms);
        self.times.lap("life");

        self.attack_cooldown_ms = self.attack_cooldown_ms.saturating_sub(dt_ms);
        let env_view = self.environment_view();
        let player_pos = self.player.body.pos;
        let player_eye = out.camera.eye;
        let mut fx = StepFrameEnv {
            env: &env_view,
            player_pos,
            player_eye,
            drops: &mut pack_drops,
            notices: &mut notices,
            pending_damage: &mut pending_damage,
        };
        let (actor_attacked, used_actor) =
            self.route_actor_interactions(&input, &out, survival.as_deref_mut(), &mut fx);
        let mut requests = Vec::new();
        let used = (input.use_pressed, used_actor);
        self.handle_mining_event(
            self.tool_mining(out.mining, used, out.target, survival.as_deref()),
            &input,
            actor_attacked,
            survival.as_deref_mut(),
            &mut fx,
            &mut requests,
        );
        let mut placed = None;
        if !used_actor {
            placed = self.place_block(
                out.action,
                out.target,
                &out.camera,
                held,
                hand,
                survival.as_deref_mut(),
                &mut requests,
            );
        }
        #[cfg_attr(not(feature = "factory"), allow(unused_mut))]
        let mut opened = None;
        let mut chest = None;
        let mut furnace = None;
        #[cfg_attr(not(feature = "factory"), allow(unused_mut, unused_variables))]
        let mut sorter: Option<BlockPos> = None;
        #[cfg_attr(not(feature = "factory"), allow(unused_mut, unused_variables))]
        let mut tank: Option<BlockPos> = None;
        #[cfg(feature = "factory")]
        let mut cover = None;
        #[cfg_attr(not(feature = "vault"), allow(unused_mut))]
        let mut opened_vault = None;
        let mut bench = false;
        // 交互提示先攒着：此时 `notices` 还被步进上下文借着，帧末再并进去。
        let mut use_notes: Vec<String> = Vec::new();
        let quick = !used_actor
            && self.quick_machine(&input, &out, survival.as_deref_mut(), &mut use_notes);
        let mut used_block = used_actor || quick;
        if !used_block {
            if let Some(UseAction::Use(cell)) = out.action {
                let p = pos(cell);
                used_block = self.life_toggle_door(p)
                    || self.use_openable(p, survival.as_deref(), &mut use_notes)
                    || self.use_puzzle(p, survival.as_deref(), &mut use_notes);
                if !used_block
                    && self.registry.lookup(mw_sandbox::bed::BED_BLOCK).is_some()
                    && self.dim.streamer.world().block(p)
                        == self.registry.lookup(mw_sandbox::bed::BED_BLOCK)
                {
                    used_block = true;
                    use_notes.extend(self.life_sleep(p));
                }
                #[cfg(feature = "factory")]
                if !used_block {
                    used_block = self.use_vacuum_card(p, survival.as_deref(), &mut use_notes);
                }
                #[cfg(feature = "factory")]
                if !used_block {
                    // 手持面件右键宿主：开面件窗口，不开宿主自己的窗口。
                    let normal = out.target.map_or(IVec3::Y, |h| h.normal);
                    cover = self.cover_target(p, normal, survival.as_deref());
                    used_block = cover.is_some();
                }
                if !used_block {
                    #[cfg(feature = "factory")]
                    {
                        opened = self.factory_window_target(p);
                    }
                    #[cfg(feature = "factory")]
                    {
                        // 分拣管和筛管都开名单窗口（筛管只有入口过滤一行）。
                        sorter = self.opens_pipe_settings(p).then_some(p);
                    }
                    #[cfg(feature = "factory")]
                    {
                        tank = Some(p)
                            .filter(|&p| self.is_tank_at(p) || self.site_page_at(p).is_some());
                    }
                    let base = &self.dim.simulation.state().base;
                    let world = self.dim.streamer.world();
                    chest = (base.chests.is_chest(world, p) || self.is_disposal(p)).then_some(p);
                    furnace = base.furnaces.is_furnace(world, p).then_some(p);
                    #[cfg(feature = "vault")]
                    {
                        opened_vault = self.vault_window_target(p, survival.as_deref());
                    }
                    bench = self.dim.streamer.world().block(p)
                        == self.registry().lookup("base:workbench");
                    // 通用“使用方块”：工业线登记的右键交互（转动之类），不开窗口。
                    #[cfg(feature = "factory")]
                    if opened.is_none() {
                        used_block = self.use_factory_block(p);
                        if let Some(key) = self.industry().and_then(|i| i.take_notice()) {
                            use_notes.push(crate::i18n::tr(key));
                        }
                    }
                    if !used_block
                        && opened.is_none()
                        && chest.is_none()
                        && furnace.is_none()
                        && sorter.is_none()
                        && tank.is_none()
                        && opened_vault.is_none()
                        && !bench
                    {
                        let normal = out.target.map_or(IVec3::Y, |h| h.normal);
                        let mut io = fx.io(survival.as_deref_mut());
                        used_block = self.dispatch_use_block(p, normal, &mut io);
                    }
                }
            } else if input.use_pressed && out.action.is_none() && held.is_none() {
                if let Some(hit) = out.target {
                    let mut io = fx.io(survival.as_deref_mut());
                    used_block = self.dispatch_use_block(pos(hit.cell), hit.normal, &mut io);
                }
            }
        }
        #[cfg(feature = "factory")]
        {
            let bare = input.use_pressed && out.action.is_none() && held.is_none();
            opened = self.late_window(pouch, bare, out.target.map(|h| pos(h.cell)), opened);
        }
        self.times.lap("edit");
        let update = self.stream_around(&out.camera);
        self.times.lap("streamer");
        let events = self.dim.streamer.world_mut().drain_events();
        self.dim.actors.on_world_events(&events);
        self.dim.actors.step_frame(time);
        {
            let mut io = fx.io(survival.as_deref_mut());
            self.dispatch_step_ctx(&events, time, &mut io);
        }
        let device_events = self.device_events(&events);
        #[cfg(feature = "factory")]
        self.report_rain(env_view.precipitation >= 50);
        let mut scene = Frame {
            streamer: &mut self.dim.streamer,
            registry: &self.registry,
            player: &self.player,
            bindings: &self.bindings,
            physics: &mut self.dim.physics,
            survival: survival.as_deref_mut().map(Survival::borrow_frame),
            events: &device_events,
            terrain_events: &events,
            dt,
            eye: out.camera.eye,
            action: out.action,
            target: out.target,
            pressed: input.use_pressed,
            drops: pack_drops,
            notices: &mut notices,
            #[cfg(feature = "factory")]
            vacuum_enabled: crate::actions::vacuum::enabled(&self.dim.simulation),
            #[cfg(feature = "factory")]
            vacuum_changed: false,
            #[cfg(feature = "factory")]
            industry_pool: self.industry_pool.as_ref(),
            times: &mut self.times,
            requests,
            results: Vec::new(),
        };
        self.dim.simulation.advance(elapsed, &mut scene);
        let (drops, results) = (scene.drops, scene.results);
        #[cfg(feature = "factory")]
        self.pump_site_writes();
        self.feed.publish(events);
        self.advance_parked();
        placed = self
            .finish_actions(results, survival.as_deref_mut(), &mut notices)
            .or(placed);
        for (source, amount) in pending_damage {
            self.apply_damage(source, amount);
        }
        self.advance_environment();
        let (autosave_due, save_notices) = self.tick_saving(update.evicted, dt);
        self.times.lap("save");
        notices.extend(use_notes);
        let name = self.holding_name(survival.as_deref(), held);
        (
            FrameOutput {
                camera: out.camera,
                meshes: update.meshes,
                removed: self.take_stale_meshes(update.removed),
                target: out.target,
                mining: out.mining,
                holding: name,
                drops,
                opened,
                opened_vault,
                notices,
                chest,
                furnace,
                #[cfg(feature = "factory")]
                sorter,
                #[cfg(feature = "factory")]
                cover,
                #[cfg(feature = "factory")]
                tank,
                #[cfg(feature = "factory")]
                label: None,
                vitals: self.vitals_view(),
                died,
                autosave_due,
                save_notices,
                placed,
                bench,
                environment: self.environment_view(),
                actors: self.dim.actors.instances(1.0),
            },
            used_block,
        )
    }
}
