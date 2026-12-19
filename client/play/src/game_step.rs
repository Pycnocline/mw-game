//! 单帧推进：输入门控、饥饿/生命、挖掘放置、区块流与调度钩子。

use crate::game::{FrameOutput, VoxelGame};
use crate::production::Frame;
use crate::survival::{Hand, Survival};
use glam::IVec3;
use mw_player::{FrameInput, MiningEvent, UseAction, WorldView};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, AIR};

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
        self.times.begin();
        self.settle_teleport();
        let mut input = self.gate_input(*input);
        let mut notices = Vec::new();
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
        self.tick_hunger(&mut input, survival.as_deref_mut(), dt);
        crate::creative::prepare(&mut input, survival.as_deref());
        self.times.lap("hunger");
        let out = {
            let view = WorldView::new(self.streamer.world(), &*self.registry);
            self.player.update(&view, &input, dt)
        };
        self.times.lap("player");
        let died = self.tick_life(&out.report, survival.as_deref_mut(), dt);
        self.times.lap("life");
        if let MiningEvent::Break(cell) = out.mining {
            let at = pos(cell);
            let block = self.streamer.world().block(at);
            self.streamer.world_mut().set_block(at, AIR);
            if let Some(b) = block {
                crate::doors::break_door_partner(self.streamer.world_mut(), &*self.registry, at, b);
            }
            if let (Some(s), Some(b)) = (survival.as_deref_mut(), block) {
                if mw_world::can_harvest(self.registry.harvest(b), input.held_tool) {
                    if let Some(state) = self.simulation.edit(mw_mod_drops::DROPS_ID) {
                        state
                            .base
                            .loose
                            .drop_broken(s.items, s.mode, &self.bindings, b, at);
                    }
                }
                if s.mode == crate::survival::Mode::Survival {
                    if let Some(held_stack) = s.inv.held() {
                        if s.items.get(held_stack.item).tool.is_some() {
                            match s.items.damage_tool(held_stack, 1) {
                                Some(updated) => s.inv.inv.set(s.inv.selected, Some(updated)),
                                None => {
                                    s.inv.inv.set(s.inv.selected, None);
                                    notices.push(format!(
                                        "{} 已损坏",
                                        s.items.get(held_stack.item).name
                                    ));
                                }
                            }
                        }
                    }
                }
            }
        }
        let mut placed = None;
        if let (Some(UseAction::Place(cell)), Some(block)) = (
            out.action,
            self.block_to_place(out.action, out.target, &out.camera, held),
        ) {
            let at = pos(cell);
            let is_door = crate::doors::DoorIds::lookup(self.registry.as_ref())
                .is_some_and(|d| block == d.lower_closed);
            let ok = if is_door {
                let body = self.player.body.aabb(&self.player.cfg);
                crate::doors::place_door(self.streamer.world_mut(), &*self.registry, at, |p| {
                    body.overlaps_cell(IVec3::new(p.x, p.y, p.z))
                })
            } else {
                self.streamer.world_mut().set_block(at, block);
                true
            };
            if ok {
                placed = Some(at);
                if let Some(s) = survival.as_deref_mut() {
                    s.consume_from(hand);
                }
            }
        }
        #[cfg_attr(not(feature = "factory"), allow(unused_mut))]
        let mut opened = None;
        let mut chest = None;
        let mut furnace = None;
        #[cfg_attr(not(feature = "vault"), allow(unused_mut))]
        let mut opened_vault = None;
        let mut bench = false;
        let mut used_door = false;
        if let Some(UseAction::Use(cell)) = out.action {
            let p = pos(cell);
            used_door =
                crate::doors::toggle_door(self.streamer.world_mut(), &*self.registry, p).is_some();
            if !used_door {
                #[cfg(feature = "factory")]
                {
                    opened = self
                        .simulation
                        .state()
                        .factory
                        .as_ref()
                        .filter(|f| f.industry.is_machine(p))
                        .map(|_| p);
                }
                chest = Some(p).filter(|&p| {
                    self.simulation
                        .state()
                        .base
                        .chests
                        .is_chest(self.streamer.world(), p)
                });
                furnace = Some(p).filter(|&p| {
                    self.simulation
                        .state()
                        .base
                        .furnaces
                        .is_furnace(self.streamer.world(), p)
                });
                #[cfg(feature = "vault")]
                {
                    opened_vault = self
                        .simulation
                        .state()
                        .vault
                        .as_ref()
                        .filter(|v| v.is_terminal(p))
                        .map(|_| p);
                }
                bench = self.streamer.world().block(p) == self.registry().lookup("base:workbench");
            }
        }
        self.times.lap("edit");
        let update = self.streamer.update(BlockPos::new(
            out.camera.eye.x.floor() as i32,
            out.camera.eye.y.floor() as i32,
            out.camera.eye.z.floor() as i32,
        ));
        self.times.lap("streamer");
        // 世界事件交给工厂与生物，也就不会在队列里累积。
        let events = self.streamer.world_mut().drain_events();
        self.actors.on_world_events(&events);
        self.actors.step_dt(dt);
        let device_events = self.device_events(&events);
        let mut scene = Frame {
            streamer: &mut self.streamer,
            registry: &self.registry,
            player: &self.player,
            bindings: &self.bindings,
            falling: &mut self.falling,
            fluids: &mut self.fluids,
            survival: survival.as_deref_mut().map(Survival::borrow_frame),
            events: &device_events,
            terrain_events: &events,
            dt,
            eye: out.camera.eye,
            action: out.action,
            target: out.target,
            pressed: input.use_pressed,
            drops: Vec::new(),
            notices: &mut notices,
            times: &mut self.times,
        };
        self.simulation.advance(
            std::time::Duration::try_from_secs_f32(dt).unwrap_or_default(),
            &mut scene,
        );
        let drops = scene.drops;
        self.advance_environment();
        if let Some(s) = self.saving.as_ref() {
            s.evicted(update.evicted);
        }
        let mut autosave_due = false;
        if self.saving.as_mut().is_some_and(|s| s.due(dt)) {
            if self.manual_autosave {
                autosave_due = true;
            } else if let Err(e) = self.save() {
                eprintln!("自动存档失败：{e}");
            }
        }
        self.times.lap("save");
        let name = self.holding_name(survival.as_deref(), held);
        (
            FrameOutput {
                camera: out.camera,
                meshes: update.meshes,
                removed: update.removed,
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
                label: None,
                vitals: self.vitals_view(),
                died,
                autosave_due,
                placed,
                bench,
                environment: self.environment_view(),
                actors: self.actors.instances(1.0),
            },
            used_door,
        )
    }
}
