//! 站点的只读查询：设备数、运转种类、堆芯燃料棒寿命、汽轮机进汽阀与聚变环充能，界面与测试读；以及宿主告知的厂房条件。

use crate::kind::Kind;
use crate::site::PowerPlantSite;
use mw_world::BlockPos;

impl PowerPlantSite {
    /// 站点当前的设备数。
    pub fn count(&self) -> usize {
        self.plants
            .rows
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .len()
    }

    /// 设备的运转种类，按控制器位置，供界面读。
    pub fn kind_at(&self, pos: BlockPos) -> Option<Kind> {
        self.plants
            .rows
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(&pos)
            .map(|p| p.kind)
    }

    /// 裂变堆芯某格燃料棒的剩余寿命（半毫秒），按控制器位置；不是裂变堆芯返回 `None`。
    pub fn fission_life(&self, pos: BlockPos, row: usize, col: usize) -> Option<u64> {
        let rows = self.plants.rows.read().unwrap_or_else(|e| e.into_inner());
        rows.get(&pos)?.device.rod_life(row, col)
    }

    /// 设定汽轮机进汽阀（毫升/秒），按控制器位置；不是汽轮机返回 `false`。
    pub fn set_valve(&self, pos: BlockPos, ml_s: u64) -> bool {
        let mut rows = self.plants.rows.write().unwrap_or_else(|e| e.into_inner());
        rows.get_mut(&pos).is_some_and(|p| p.device.set_valve(ml_s))
    }

    /// 汽轮机进汽阀的有效值、默认值与上限（毫升/秒），按控制器位置；没装叶轮或不是汽轮机为 `None`。
    pub fn valve_range(&self, pos: BlockPos) -> Option<(u64, u64, u64)> {
        let rows = self.plants.rows.read().unwrap_or_else(|e| e.into_inner());
        rows.get(&pos)?.device.valve_range()
    }

    /// 聚变环的充能进度，按控制器位置：缓冲能量（毫单位）与是否已启动；不是聚变环返回 `None`。
    pub fn fusion_charge(&self, pos: BlockPos) -> Option<(u64, bool)> {
        let rows = self.plants.rows.read().unwrap_or_else(|e| e.into_inner());
        rows.get(&pos)?.device.charge()
    }

    /// 更新需要反应堆厂房的设备。`qualified` 按控制器位置回答在不在合格的厂房里，
    /// 厂房还在检测、一时说不准时回答 `None`，设备沿用上次的结论。
    pub fn update_shelter(&self, qualified: impl Fn(BlockPos) -> Option<bool>) {
        let mut rows = self.plants.rows.write().unwrap_or_else(|e| e.into_inner());
        for (&pos, plant) in rows.iter_mut() {
            let Some(before) = plant.device.shelter() else {
                continue;
            };
            if let Some(now) = qualified(pos).filter(|&now| now != before) {
                plant.device.set_shelter(now);
            }
        }
    }

    /// 需要反应堆厂房的设备现在是否算在合格的厂房里，按控制器位置；不需要厂房的为 `None`。
    pub fn shelter(&self, pos: BlockPos) -> Option<bool> {
        let rows = self.plants.rows.read().unwrap_or_else(|e| e.into_inner());
        rows.get(&pos)?.device.shelter()
    }
}
