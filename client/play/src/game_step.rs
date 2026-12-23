//! 单帧推进：输入门控、饥饿/生命、挖掘放置、区块流与调度钩子。

mod windows;

use crate::game::{FrameOutput, VoxelGame};
use crate::game_interact::StepFrameEnv;
use crate::production::Frame;
use crate::survival::{Hand, Mode, Survival};
use glam::IVec3;
use mw_player::FrameInput;
use mw_world::BlockPos;
use mw_world::BlockRegistry as _;
use std::time::Duration;
use windows::Click;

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
        let mut input = self.ride(self.gate_input(*input), dt);
        let mut notices = std::mem::take(&mut self.life.pending_notices);
        input = self.drive(input, time.to, survival.as_deref_mut(), &mut notices);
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
        input.block_passable = held.is_some_and(|b| !self.registry.is_solid(b));
        self.times.lap("input");
        self.tick_hunger(&mut input, survival.as_deref_mut(), player_ms, &mut notices);
        crate::creative::prepare(&mut input, survival.as_deref());
        self.times.lap("hunger");
        self.wear_effects(survival.as_deref());
        let own = survival.as_deref_mut();
        let pos_before = self.player.body.pos;
        self.settle_forces(time.from, time.to);
        let mut out = self.walk(&input, dt, time.to, (held, hand), own, &mut notices);
        self.aim_at_home(&mut out);
        self.times.lap("player");
        let activity = if survival
            .as_deref()
            .is_some_and(|s| s.mode == Mode::Survival)
            && !self.player.body.flying
            && !self.teleporting()
        {
            let delta = self.player.body.pos - pos_before;
            let horiz = delta.x.hypot(delta.z);
            let mut act = mw_mod_diet::Activity::default();
            if horiz.is_finite() && horiz <= 4.0 {
                let mm = (horiz * 1000.0).round() as u32;
                if self.player.body.in_liquid {
                    act.swim_mm = mm;
                } else if self.player.body.sprinting {
                    act.sprint_mm = mm;
                }
            }
            if out.report.jumped {
                if self.player.body.sprinting {
                    act.sprint_jumps = 1;
                } else {
                    act.jumps = 1;
                }
            }
            act
        } else {
            mw_mod_diet::Activity::default()
        };
        let died = self.tick_life(&out.report, survival.as_deref_mut(), player_ms, activity);
        self.times.lap("life");

        self.attack_cooldown_ms = self.attack_cooldown_ms.saturating_sub(dt_ms);
        let env_view = self.environment_view();
        let player_pos = self.player.body.pos;
        let player_eye = out.camera.eye;
        let mut fx = StepFrameEnv {
            env: &env_view,
            player_pos,
            player_eye,
            player_sprinting: self.player.body.sprinting,
            drops: &mut pack_drops,
            notices: &mut notices,
            pending_damage: &mut pending_damage,
        };
        let (actor_attacked, used_actor) =
            self.route_actor_interactions(&input, &out, survival.as_deref_mut(), &mut fx);
        let mut requests = Vec::new();
        let used_actor = used_actor || self.step_sculpt_tool(&input, &mut out, fx.notices);
        let used = (input.use_pressed, used_actor);
        let pre_break = match out.mining {
            mw_player::MiningEvent::Break(cell) => {
                let p = pos(cell);
                self.block(p).map(|b| (p, b))
            }
            _ => None,
        };
        self.handle_mining_event(
            self.tool_mining(out.mining, used, out.target, survival.as_deref()),
            &input,
            actor_attacked,
            survival.as_deref_mut(),
            &mut fx,
            &mut requests,
        );
        let area =
            !used_actor && self.use_area_builder(&input, survival.as_deref_mut(), fx.notices);
        let used_actor = used_actor || area;
        let mut placed = None;
        #[cfg(feature = "factory")]
        if !used_actor {
            let (own, held) = (survival.as_deref_mut(), (held, hand));
            placed = self.join_line(&mut out.action, out.target, held, own, fx.notices);
        }
        #[cfg(feature = "farm")]
        let used_actor = used_actor
            || (placed.is_none() && {
                let mut io = fx.io(survival.as_deref_mut());
                self.try_plant_on_place(&input, out.action, out.target, &mut io)
            });
        if !used_actor && placed.is_none() {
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
        let windows = self.use_target(
            &input,
            &out,
            survival.as_deref_mut(),
            &mut fx,
            Click {
                used_actor,
                empty_hand: held.is_none(),
                #[cfg(feature = "factory")]
                pouch,
            },
        );
        self.times.lap("edit");
        self.sync_load_tickets(time.to);
        self.step_dwell(dt_ms);
        let update = self.stream_around(&out.camera);
        self.times.lap("streamer");
        let events = self.dim.streamer.world_mut().drain_events();
        self.dim.actors.on_world_events(&events);
        self.dim.spaces.on_world_events(&events);
        let sim_range = self.sim_range();
        self.dim.actors.step_frame_in(time, Some(&sim_range));
        self.drop_actors(time);
        self.step_circuit(&events, time.to);
        crate::casting::on_events(&mut self.dim.casting, &self.registry, &events);
        self.note_rigs(&events);
        {
            let mut io = fx.io(survival.as_deref_mut());
            self.dispatch_step_ctx(&events, time, Some(&sim_range), &mut io);
        }
        let device_events =
            crate::save_settle::device_events(self.dim.streamer.world(), self.terrain_end, &events);
        #[cfg(feature = "factory")]
        self.report_rain(env_view.precipitation >= 50);
        let decks = self.dim.spaces.decks(out.camera.eye);
        let rider = survival.as_ref().and_then(|_| self.pull_rider_drops(dt));
        let mut scene = Frame {
            streamer: &mut self.dim.streamer,
            registry: &self.registry,
            player: &self.player,
            bindings: &self.bindings,
            physics: &mut self.dim.physics,
            phys_registry: &self.physics,
            survival: survival.as_deref_mut().map(Survival::borrow_frame),
            events: &device_events,
            terrain_events: &events,
            dt,
            eye: out.camera.eye.as_vec3(),
            sim_range: Some(&sim_range),
            decks,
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
            rider,
        };
        self.dim.simulation.advance(elapsed, &mut scene);
        let (drops, results) = (scene.drops, scene.results);
        self.launch_loose();
        self.step_active_space_drops(time.from, time.to);
        #[cfg(feature = "factory")]
        self.sync_forge_rings();
        self.feed.publish(events);
        self.advance_parked();
        self.freight_tick(&mut notices);
        placed = self
            .finish_actions(results, survival.as_deref_mut(), &mut notices)
            .or(placed);
        self.settle_damage(pending_damage);
        self.drain_armor_wear(survival.as_deref_mut());
        self.advance_environment();
        let (autosave_due, save_notices) = self.tick_saving(update.evicted, dt);
        self.times.lap("save");
        notices.extend(windows.notes);
        let name = self.holding_name(survival.as_deref(), held);
        self.in_hand = self.holding_key(survival.as_deref(), held);
        let space_mining = self.dim.spaces.take_block_cue();
        let fx_events = self.collect_fx_events(crate::fx_events::FxInputs {
            mining: out.mining,
            pre_break,
            placed,
            space_cue: space_mining,
            entered_liquid: out.report.entered_liquid,
            left_liquid: out.report.left_liquid,
            died: died.is_some(),
            camera: &out.camera,
        });
        let mut frame = FrameOutput {
            camera: out.camera,
            meshes: update.meshes,
            removed: self.take_stale_meshes(update.removed),
            target: out.target,
            mining: out.mining,
            holding: name,
            drops,
            opened: windows.opened,
            opened_vault: windows.opened_vault,
            notices,
            chest: windows.chest,
            furnace: windows.furnace,
            #[cfg(feature = "factory")]
            sorter: windows.sorter,
            #[cfg(feature = "factory")]
            cover: windows.cover,
            #[cfg(feature = "factory")]
            tank: windows.tank,
            #[cfg(feature = "factory")]
            label: None,
            vitals: self.vitals_view(),
            died,
            autosave_due,
            save_notices,
            placed,
            space_mining,
            bench: windows.bench,
            environment: self.environment_view(),
            actors: self.dim.actors.instances(1.0),
            fx_events,
        };
        self.show_opened(&mut frame);
        (frame, windows.used)
    }
}
