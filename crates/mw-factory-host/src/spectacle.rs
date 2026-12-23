//! 工厂里远远就看得到的运转景象，单机直接画，联机随区块下发。

use crate::FactoryState;
use mw_world::spectacle::Spectacle;
use mw_world::{BlockAccess, BlockPos};

impl FactoryState {
    /// 每处景象和它归属的格子；联机按那一格所在的区块下发。
    pub fn spectacles(&self, world: &dyn BlockAccess) -> Vec<(BlockPos, Spectacle)> {
        let forges = self.star_forges.lit().into_iter();
        let forges = forges.map(|(at, core)| (at, Spectacle::star_forge(core)));
        let plants = self.powerplants.spectacles(world).into_iter();
        let screens = self.monitor_spectacles().into_iter();
        let all = forges.chain(plants.map(|s| (s.at, s)));
        all.chain(screens.map(|s| (s.at, s))).collect()
    }
}
