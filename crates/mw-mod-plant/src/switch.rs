//! 控制柜的启停开关：关掉的柜子不再带工位，超出其余柜子名额的工位停下，做到一半的料退回厂里。

use mw_world::BlockPos;

use crate::catalog::Part;
use crate::rig::{Module, Rigs};
use crate::site::PlantSite;

impl PlantSite {
    /// 开或关 `pos` 这台控制柜；那里不是成形厂房里的控制柜时返回 `false`。
    pub fn set_switch(&mut self, pos: BlockPos, on: bool) -> bool {
        if self.switch(pos).is_none() {
            return false;
        }
        let mut halls = self.halls.values_mut();
        let Some(hall) = halls.find(|h| h.pieces.contains_key(&pos)) else {
            return false;
        };
        let changed = match on {
            true => hall.off.remove(&pos),
            false => hall.off.insert(pos),
        };
        if changed {
            hall.rigs = Rigs::assemble(&self.catalog, &hall.pieces, &hall.off);
            hall.sync_devices(&self.catalog, hall.rigs.ready());
        }
        true
    }

    /// `pos` 这台控制柜开着没有；不是成形厂房里的控制柜为 `None`。
    pub fn switch(&self, pos: BlockPos) -> Option<bool> {
        let hall = self.halls.values().find(|h| h.pieces.contains_key(&pos))?;
        let control = self.catalog.part(hall.pieces[&pos]) == Some(Part::Module(Module::Control));
        control.then(|| !hall.off.contains(&pos))
    }
}
