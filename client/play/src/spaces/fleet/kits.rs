//! 手持“整车”物品右键：车尾贴着指的地方放下一辆现成的载具，单机当场放，联机发命令。
use super::free;
use crate::game::VoxelGame;
use crate::survival::Survival;
use mw_fleet::{Heading, Kit, SpaceKey};
use mw_player::{raycast, FrameInput, WorldView};
use mw_world::BlockPos;

impl VoxelGame {
    /// 右键时手里拿着整车就放下它，并吃掉这次右键。
    pub(super) fn use_kit(
        &mut self,
        input: &mut FrameInput,
        survival: Option<&mut Survival<'_>>,
        notices: &mut Vec<String>,
    ) {
        let riding = self.driving().is_some() || self.dim.spaces.rider.current().is_some();
        let Some(survival) = survival.filter(|_| input.use_pressed && !riding) else {
            return;
        };
        let held = survival.inv.held();
        let plan = held.and_then(|h| mw_vehicle_plan::plan_of(&survival.items.get(h.item).key));
        let Some(plan) = plan else { return };
        (input.use_pressed, input.use_held) = (false, false);
        let Some(at) = self.kit_spot() else { return };
        let way = self.player.look.direction();
        let heading = Heading::toward(way.x, way.z);
        if self.remote_life.is_some() {
            self.ask_deploy(at, heading);
            return;
        }
        match self.deploy_vehicle(plan, at, heading) {
            Ok(_) => survival.consume_placed(),
            Err(why) => notices.push(why),
        }
    }

    /// 视线指着的水面，或点中的方块旁边那一格。
    fn kit_spot(&self) -> Option<BlockPos> {
        let eye = self.player.camera().eye;
        let way = self.player.look.direction();
        let world = WorldView::new(self.dim.streamer.world(), &*self.registry);
        let hit = raycast(&world, eye, way, self.player.cfg.reach);
        let water = crate::bucket_use::first_fluid(self, eye.to_array(), way.to_array());
        let near = |p: &BlockPos| {
            let mid = glam::Vec3::new(p.x as f32, p.y as f32, p.z as f32) + 0.5;
            hit.is_none_or(|h| mid.as_dvec3().distance(eye) < f64::from(h.distance + 1.0))
        };
        water.map(|(p, _)| p).filter(near).or_else(|| {
            let c = hit?.adjacent();
            Some(BlockPos::new(c.x, c.y, c.z))
        })
    }

    /// 放下一辆现成的载具：车尾贴着 `at`，车头朝 `heading`。放不下时返回原因。
    pub fn deploy_vehicle(
        &mut self,
        plan: &str,
        at: BlockPos,
        heading: Heading,
    ) -> Result<SpaceKey, String> {
        let kit = Kit::of_plan(plan, &*self.registry)
            .ok_or_else(|| crate::i18n::tr("play.vehicle.unknown"))?;
        let registry = self.registry.clone();
        let host = &mut self.dim.spaces;
        let Some(yard) = host.yard.as_mut() else {
            return Err(crate::i18n::tr("play.vehicle.unknown"));
        };
        yard.fleet
            .deploy(
                self.dim.streamer.world(),
                &mut host.spaces,
                &yard.catalog,
                &kit,
                (at, heading),
                &|b| free(&*registry, b),
            )
            .map_err(|e| e.to_string())
    }
}
