//! 停车：放回世界，把被盖住的人让出来。
use super::free;
use crate::game::VoxelGame;
use mw_player::WorldView;
use mw_space_store::SpaceKey;
use mw_world::BlockPos;

impl VoxelGame {
    /// 把停稳的载具放回世界。
    pub fn park_vehicle(&mut self, key: SpaceKey) -> Result<BlockPos, String> {
        self.settle_works();
        let registry = self.registry.clone();
        let Some(yard) = self.dim.spaces.yard.as_mut() else {
            return Err(crate::i18n::tr("play.vehicle.offline"));
        };
        let pre_pose = yard.fleet.pose(key);
        let world = self.dim.streamer.world_mut();
        let spaces = &mut self.dim.spaces.spaces;
        let parked = yard
            .fleet
            .park(world, spaces, &yard.catalog, key, &|b| free(&*registry, b))
            .map_err(|e| e.to_string())?;
        self.evacuate_space_drops(key, pre_pose);
        self.move_cargo(&parked.moved, parked.turn, &[]);
        self.touch_works(key);
        self.lift_out();
        Ok(parked.core)
    }

    /// 载具摆正时方块可能盖住站在上面的人，往上让到空处。
    fn lift_out(&mut self) {
        let view = WorldView::new(self.dim.streamer.world(), &*self.registry);
        let shape = self.player.body.aabb(&self.player.cfg);
        let up = (0..12).map(|i| i as f32 * 0.25);
        let clear = |up: &f32| {
            !mw_player::collide::any_solid(
                &view,
                &shape.translated(glam::DVec3::Y * f64::from(*up)),
            )
        };
        if let Some(up) = up.into_iter().find(clear).filter(|up| *up > 0.0) {
            let feet = self.player.body.pos + glam::DVec3::Y * f64::from(up);
            self.dim.spaces.step_out();
            self.player.teleport(feet);
        }
    }
}
