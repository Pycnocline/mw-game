//! 远端帧仅运行输入、位置预测、方块预测与网格更新。不开本地模拟、拾取或玩法包回调。
use crate::{
    game::{FrameOutput, VoxelGame},
    survival::{Hand, Survival},
};
use mw_player::{FrameInput, MiningEvent, UseAction};
use mw_world::BlockRegistry as _;
use mw_world::{BlockPos, AIR};

impl VoxelGame {
    pub(crate) fn remote_step(
        &mut self,
        input: &FrameInput,
        dt: f32,
        mut survival: Option<&mut Survival<'_>>,
    ) -> (FrameOutput, bool) {
        self.times.begin();
        // 死着时输入全部作废，只保留视角转动，与单机一致。
        let mut input = self.ride(self.gate_input(*input), dt);
        let mut notes = std::mem::take(&mut self.life.pending_notices);
        input = self.remote_drive(input, dt, survival.as_deref_mut(), &mut notes);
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
        crate::creative::prepare(&mut input, survival.as_deref());
        if survival
            .as_deref()
            .is_some_and(|s| s.mode == crate::survival::Mode::Survival)
            && (self.life.dom.limits().sprint_blocked || self.life.hunger.is_eating())
        {
            input.movement.sprint = false;
            input.sprint_pressed = false;
        }
        self.wear_effects(survival.as_deref());
        let now_ms = self.remote_space_ms();
        let own = survival.as_deref_mut();
        let mut out = self.walk(&input, dt, now_ms, (held, hand), own, &mut notes);
        self.aim_at_home(&mut out);
        // 选区权杖点掉的这一下，不再挖、放、开窗。
        if self.step_sculpt_tool(&input, &mut out, &mut notes) {
            out.action = None;
            input.use_pressed = false;
            input.use_held = false;
        }
        let mut pre_break = None;
        if let MiningEvent::Break(cell) = out.mining {
            let p = BlockPos::new(cell.x, cell.y, cell.z);
            pre_break = self.block(p).map(|b| (p, b));
            if !self.predict_remote_edit(p, AIR) {
                out.mining = MiningEvent::Idle;
                pre_break = None;
            } else {
                self.fx.note_local_break([cell.x, cell.y, cell.z]);
            }
        }
        // 移动由本机走、服务端核对位姿，升降台与弹跳垫在这里起作用。
        self.tick_lift(&out.report);
        if let Some(landing) = out.report.landed {
            self.bounce_on_pad(&landing);
        }
        self.pick_remote_attack(&input, &out, dt);
        let mut ask = Default::default();
        // 框选与蓝图：排活儿，够得着的当场做。
        self.run_build(&out, survival.as_deref_mut(), &mut notes);
        #[cfg(feature = "factory")]
        self.run_remote_jobs((dt.max(0.) * 1000.) as u32);
        // 喂到工作犬或照料牲畜上的这次按键不再开门、开窗或放方块。
        let held_key = survival
            .as_deref()
            .and_then(|s| s.inv.held().map(|st| s.items.get(st.item).key.as_str()));
        if self.pick_remote_feed(&input, &out, held_key) {
            out.action = None;
        }
        #[cfg(feature = "factory")]
        let joined = (survival.is_some() && hand == Hand::Main)
            .then(|| self.join_remote_line(&mut out.action, out.target, held, &mut notes))
            .flatten();
        #[cfg(not(feature = "factory"))]
        let joined = None;
        let boat = self.pick_remote_boat(&input, &out, survival.as_deref());
        if boat {
            out.action = None;
        }
        if self.pick_remote_light(out.action, out.target, held) {
            out.action = None;
        }
        let villager = self.pick_remote_villager(&input, &out, survival.as_deref());
        if villager {
            out.action = None;
        }
        let area = self.use_area_builder(&input, survival.as_deref_mut(), &mut notes);
        if area {
            out.action = None;
        }
        let fire = self.pick_remote_fire(out.action, survival.as_deref())
            || self.pick_remote_wand(input.use_pressed, out.target, survival.as_deref());
        let used = area || boat || villager || fire || self.pick_remote_use(out.action);
        let used = used
            || matches!(out.action, Some(UseAction::Use(c))
                if self.pick_remote_chip(BlockPos::new(c.x, c.y, c.z), &mut notes));
        // 门铃没有状态：本机先响，再告诉服务端让附近的人听到。
        let rang = match out.action {
            Some(UseAction::Use(c)) if !used => {
                let rang = self.use_utility(BlockPos::new(c.x, c.y, c.z), &mut notes);
                if rang {
                    self.push_remote_use(crate::remote::RemoteCmd::Interact { pos: c.to_array() });
                }
                rang
            }
            _ => false,
        };
        let used = used || rang;
        #[cfg(feature = "factory")]
        let used = used || self.pick_remote_card(out.action, survival.as_deref());
        let used = used || self.pick_remote_kit(out.action, survival.as_deref());
        #[cfg(feature = "factory")]
        let used = used || self.pick_remote_casting(out.action);
        let used =
            used || self.pick_remote_tool(input.use_pressed, out.target, survival.as_deref());
        let used =
            used || self.pick_remote_compass(input.use_pressed, out.action, survival.as_deref());
        #[cfg(feature = "vault")]
        let used = used
            || self.pick_remote_ore_compass(
                input.use_pressed,
                out.action,
                survival.as_deref(),
                &mut notes,
            );
        // 农活认手持物和方块，做了就不再放置或开窗；按住扫过的格和潜行的周围八格一并做。
        #[cfg(feature = "farm")]
        let used = used || self.pick_remote_farm(&input, &mut out, survival.as_deref());
        // 手持面件右键宿主：开面件窗口，不开宿主自己的窗口。
        #[cfg(feature = "factory")]
        let cover = (!used)
            .then(|| self.pick_cover(out.action, out.target, survival.as_deref()))
            .flatten();
        #[cfg(feature = "factory")]
        let used = used || cover.is_some();
        if !used {
            ask = self.pick_remote_window(out.action);
            // 点着箱子、工作台这类开窗方块时开窗优先，与单机一致。
            if ask.is_empty() {
                self.pick_remote_bucket(&input, &out, survival.as_deref());
            }
            #[cfg(feature = "vault")]
            if input.use_pressed && crate::vault_pocket::holds_pocket(survival.as_deref()) {
                self.ask_pocket(&mut ask);
            }
            let ms = (dt.max(0.) * 1000.) as u32;
            self.tick_remote_eating(&input, survival.as_deref(), ms);
        }
        // 空手点没搭完的多方块控制器：和单机一样开清单。
        #[cfg(feature = "factory")]
        if let Some(hit) = out
            .target
            .filter(|_| input.use_pressed && out.action.is_none() && held.is_none())
        {
            let at = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
            if self.controller_here(at) {
                ask.opened = Some(at);
            }
        }
        #[cfg(feature = "factory")]
        match &cover {
            // 按住不放也不再当成往这台里放料。
            Some(target) => self.swept = Some(target.pos),
            None => self.pick_remote_quick(&input, &out, survival.as_deref(), &mut ask),
        }
        #[cfg(feature = "factory")]
        if pouch {
            ask.opened = Some(crate::POUCH);
        }
        let mut placed = joined;
        if let (Some(UseAction::Place(cell)), Some(block)) = (
            out.action,
            self.block_to_place(out.action, out.target, &out.camera, held),
        ) {
            let pos = BlockPos::new(cell.x, cell.y, cell.z);
            // 有玩家的主手放置带上朝向，由服务端选状态族变体；其余按名字放。
            let click = out
                .target
                .filter(|_| survival.is_some() && hand == Hand::Main)
                .and_then(|hit| self.remote_click(pos, hit, &out.camera, held, block));
            // 半砖叠整格时服务端改的是被点的那一格，预测也改那一格。
            let (pos, block) = click
                .and_then(|_| self.stack_slab(out.target, block))
                .unwrap_or((pos, block));
            if self.predict_remote_place(pos, block, click) {
                placed = Some(pos);
            }
        }
        let update = self.stream_around(&out.camera);
        let events = self.dim.streamer.world_mut().drain_events();
        // 联机没有本地工厂：成形结构由收到的方块在本地认出，外壳同样合并成整板。
        #[cfg(feature = "factory")]
        if let Some(models) = self.dim.simulation.remote_models() {
            let touched = models.on_remote_events(self.dim.streamer.world(), &events);
            self.dim.streamer.remesh(touched);
        }
        self.note_rigs(&events);
        self.feed.publish(events);
        let name = self.holding_name(survival.as_deref(), held);
        self.in_hand = self.holding_key(survival.as_deref(), held);
        let alpha = self
            .remote_life
            .as_mut()
            .map_or(1.0, |state| state.interpolate(dt));
        let camera = match &mut self.remote_life {
            Some(life) => life.slip.follow(out.camera, dt),
            None => out.camera,
        };
        let space_mining = self.dim.spaces.take_block_cue();
        let fx_events = self.collect_fx_events(crate::fx_events::FxInputs {
            mining: out.mining,
            pre_break,
            placed,
            space_cue: space_mining,
            entered_liquid: out.report.entered_liquid,
            left_liquid: out.report.left_liquid,
            died: false,
            camera: &camera,
        });
        let mut shown = FrameOutput {
            camera,
            meshes: update.meshes,
            removed: update.removed,
            target: out.target,
            mining: out.mining,
            holding: name,
            drops: vec![],
            opened: ask.opened,
            opened_vault: ask.vault,
            notices: notes,
            chest: ask.chest,
            furnace: ask.furnace,
            #[cfg(feature = "factory")]
            sorter: None,
            #[cfg(feature = "factory")]
            cover,
            #[cfg(feature = "factory")]
            tank: ask.tank,
            #[cfg(feature = "factory")]
            label: self.remote_label_request(&input, survival.as_deref(), out.target),
            vitals: self.vitals_view(),
            died: None,
            autosave_due: false,
            save_notices: vec![],
            placed,
            space_mining,
            bench: ask.bench,
            environment: self.environment_view(),
            actors: self.actor_instances(alpha),
            fx_events,
        };
        self.show_opened(&mut shown);
        (shown, true)
    }
}
