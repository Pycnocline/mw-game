//! 厂里某一台设备此刻在不在干活，给画面用。
//!
//! 同型号的设备合成一组推进，只记得组里有几批在做，不记哪一台在做；
//! 这里按位置从前往后数，前几台算在干活，所以停一批只会让最后一台停下。

use mw_world::BlockPos;

use crate::site::PlantSite;

impl PlantSite {
    /// `pos` 这台设备在不在干活；不是成形厂房里的设备为 `None`。
    pub fn device_running(&self, pos: BlockPos) -> Option<bool> {
        let hall = self.halls.values().find(|h| h.devices.contains_key(&pos))?;
        let index = hall.devices[&pos];
        let spec = self.catalog.devices.get(index)?;
        let mut groups = hall.line.groups();
        let (_, group) =
            groups.find(|(id, _)| id.model == spec.model && id.recipe == spec.recipe.id)?;
        let ahead = hall.devices.range(..pos).filter(|(_, i)| **i == index);
        Some(group.busy() > ahead.count() as u64)
    }
}
