//! 远端帧仅运行输入、位置预测、方块预测与网格更新。不开本地模拟、拾取或玩法包回调。
use crate::{
    game::{FrameOutput, VoxelGame},
    survival::Survival,
};
use mw_player::{FrameInput, MiningEvent, UseAction, WorldView};
use mw_world::{BlockPos, AIR};

impl VoxelGame {
    pub(crate) fn remote_step(
        &mut self,
        input: &FrameInput,
        dt: f32,
        mut survival: Option<&mut Survival<'_>>,
    ) -> (FrameOutput, bool) {
        self.times.begin();
        let mut input = *input;
        let held = match survival.as_deref_mut() {
            Some(s) => {
                if let Some(slot) = input.slot_key.take() {
                    self.player.hotbar.select(slot);
                }
                self.player.hotbar.scroll(std::mem::take(&mut input.scroll));
                s.inv.select(self.player.hotbar.selected());
                s.placing(&self.bindings).map(|(b, _)| b)
            }
            None => Some(self.hotbar.blocks[self.player.hotbar.selected()]),
        };
        input.holds_block = held.is_some();
        crate::creative::prepare(&mut input, survival.as_deref());
        let view = WorldView::new(self.dim.streamer.world(), &*self.registry);
        let mut out = self.player.update(&view, &input, dt);
        if let MiningEvent::Break(cell) = out.mining {
            if !self.predict_remote_edit(BlockPos::new(cell.x, cell.y, cell.z), AIR) {
                out.mining = MiningEvent::Idle;
            }
        }
        self.pick_remote_attack(&input, &out, dt);
        let mut placed = None;
        if let (Some(UseAction::Place(cell)), Some(block)) = (
            out.action,
            self.block_to_place(out.action, out.target, &out.camera, held),
        ) {
            let pos = BlockPos::new(cell.x, cell.y, cell.z);
            if self.predict_remote_edit(pos, block) {
                placed = Some(pos);
            }
        }
        let eye = out.camera.eye.floor().as_ivec3();
        let update = self.dim.streamer.update(BlockPos::new(eye.x, eye.y, eye.z));
        self.dim.streamer.world_mut().drain_events();
        let name = self.holding_name(survival.as_deref(), held);
        let alpha = self
            .remote_life
            .as_mut()
            .map_or(1.0, |state| state.interpolate(dt));
        (
            FrameOutput {
                camera: out.camera,
                meshes: update.meshes,
                removed: update.removed,
                target: out.target,
                mining: out.mining,
                holding: name,
                drops: vec![],
                opened: None,
                opened_vault: None,
                notices: vec![],
                chest: None,
                furnace: None,
                #[cfg(feature = "factory")]
                label: None,
                vitals: self.vitals_view(),
                died: None,
                autosave_due: false,
                save_notices: vec![],
                placed,
                bench: false,
                environment: self.environment_view(),
                actors: self.actor_instances(alpha),
            },
            true,
        )
    }
}
