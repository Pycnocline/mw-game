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
        input.holds_block = held.is_some();
        self.times.lap("input");
        self.tick_hunger(&mut input, survival.as_deref_mut(), player_ms);
        crate::creative::prepare(&mut input, survival.as_deref());
        self.times.lap("hunger");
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
        self.handle_mining_event(
            out.mining,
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
        #[cfg_attr(not(feature = "vault"), allow(unused_mut))]
        let mut opened_vault = None;
        let mut bench = false;
        let mut used_door = used_actor;
        let mut used_bed = false;
        // 床铺提示先攒着：此时 `notices` 还被步进上下文借着，帧末再并进去。
        let mut bed_notes: Vec<String> = Vec::new();
        if !used_actor {
            if let Some(UseAction::Use(cell)) = out.action {
                let p = pos(cell);
                used_door = self.life_toggle_door(p)
                    || self.use_openable(p, survival.as_deref(), &mut bed_notes)
                    || self.use_puzzle(p, survival.as_deref(), &mut bed_notes);
                if !used_door
                    && self.registry.lookup(mw_sandbox::bed::BED_BLOCK).is_some()
                    && self.dim.streamer.world().block(p)
                        == self.registry.lookup(mw_sandbox::bed::BED_BLOCK)
                {
                    used_bed = true;
                    bed_notes.extend(self.life_sleep(p));
                }
                if !used_door && !used_bed {
                    #[cfg(feature = "factory")]
                    {
                        opened = self
                            .dim
                            .simulation
                            .state()
                            .factory
                            .as_ref()
                            .filter(|f| f.industry.is_machine(p) || f.industry.is_generator(p))
                            .map(|_| p);
                    }
                    #[cfg(feature = "factory")]
                    {
                        // 分拣管和筛管都开名单窗口（筛管只有入口过滤一行）。
                        let here = self.dim.streamer.world().block(p);
                        sorter = ["base:pipe_sorter", "base:pipe_filter", "base:route_node"]
                            .iter()
                            .filter_map(|n| self.registry.lookup(n))
                            .any(|id| here == Some(id))
                            .then_some(p);
                    }
                    #[cfg(feature = "factory")]
                    {
                        tank = Some(p).filter(|&p| self.is_tank_at(p));
                    }
                    chest = Some(p).filter(|&p| {
                        self.dim
                            .simulation
                            .state()
                            .base
                            .chests
                            .is_chest(self.dim.streamer.world(), p)
                            || self.is_disposal(p)
                    });
                    furnace = Some(p).filter(|&p| {
                        self.dim
                            .simulation
                            .state()
                            .base
                            .furnaces
                            .is_furnace(self.dim.streamer.world(), p)
                    });
                    #[cfg(feature = "vault")]
                    {
                        opened_vault = self
                            .dim
                            .simulation
                            .state()
                            .vault
                            .as_ref()
                            .filter(|v| v.is_terminal(p))
                            .map(|_| p);
                    }
                    bench = self.dim.streamer.world().block(p)
                        == self.registry().lookup("base:workbench");
                    // 通用“使用方块”：工业线登记的右键交互（转动之类），不开窗口。
                    #[cfg(feature = "factory")]
                    if opened.is_none() {
                        used_door = self.industry().is_some_and(|i| i.use_block(p));
                        if let Some(key) = self.industry().and_then(|i| i.take_notice()) {
                            bed_notes.push(crate::i18n::tr(key));
                        }
                    }
                    if !used_door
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
                        used_door = self.dispatch_use_block(p, normal, &mut io);
                    }
                }
            } else if input.use_pressed && out.action.is_none() && held.is_none() {
                if let Some(hit) = out.target {
                    let mut io = fx.io(survival.as_deref_mut());
                    used_door = self.dispatch_use_block(pos(hit.cell), hit.normal, &mut io);
                }
            }
        }
        self.times.lap("edit");
        let update = self.dim.streamer.update(BlockPos::new(
            out.camera.eye.x.floor() as i32,
            out.camera.eye.y.floor() as i32,
            out.camera.eye.z.floor() as i32,
        ));
        self.times.lap("streamer");
        let events = self.dim.streamer.world_mut().drain_events();
        self.dim.actors.on_world_events(&events);
        self.dim.actors.step_frame(time);
        {
            let mut io = fx.io(survival.as_deref_mut());
            self.dispatch_step_ctx(&events, time, &mut io);
        }
        let device_events = self.device_events(&events);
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
            industry_pool: self.industry_pool.as_ref(),
            times: &mut self.times,
            requests,
            results: Vec::new(),
        };
        self.dim.simulation.advance(elapsed, &mut scene);
        let (drops, results) = (scene.drops, scene.results);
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
        notices.extend(bed_notes);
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
            used_door || used_bed,
        )
    }
}
