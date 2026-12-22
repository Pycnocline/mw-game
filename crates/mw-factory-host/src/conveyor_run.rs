//! 传送带、机械臂与喂料漏斗的宿主接线：世界事件、传动和存档。单机与服务端共用。

use crate::industry::Industry;
use mw_machine::Dropped;
use mw_mod_logistics::site::ChestAccess;
use mw_save::StateStore;
use mw_world::{BlockId, BlockPos, World, WorldEvent};

/// 传送带与机械臂在存档里的域名。
const CONVEYOR: &str = "pipes_conveyor";

impl Industry {
    /// 处理世界事件，返回拆掉的格子上掉出来的货。
    pub(crate) fn run_conveyor(
        &mut self,
        world: &World,
        chests: &mut impl ChestAccess,
        events: &[WorldEvent],
    ) -> Vec<Dropped> {
        let back = self.conveyor.note(world, events);
        self.conveyor.rebuild(world, &self.shop.factory, chests);
        self.power_conveyor();
        self.feeders.note(world, events);
        self.feeders.rebuild(world, &self.shop.factory, chests);
        back
    }

    /// 最近 `within_ms` 毫秒内有没有漏斗从机器里接走过成品。
    pub fn product_flowing(&self, within_ms: u64) -> bool {
        let now = self.now_ms();
        let last = self.feeders.last_product_ms();
        last.is_some_and(|at| now.saturating_sub(at) <= within_ms)
    }

    /// 采石机下挖，返回要改成空气的格子。
    pub fn dig_quarries(&mut self, world: &World) -> Vec<(BlockPos, BlockId)> {
        let now = self.now_ms();
        let items = self.shop.items();
        self.conveyor
            .dig(world, now, |key| items.id(key).map(|i| i.0))
    }

    /// 把传动直接碰到的格子告诉传送带。
    pub(crate) fn power_conveyor(&mut self) {
        if self.conveyor.is_empty() {
            return;
        }
        let factory = &self.shop.factory;
        let grid = factory.plant.grid();
        let turned = factory
            .cables
            .turned_cells(|p| factory.power.is_turning(grid, p));
        self.conveyor.power(&turned);
    }

    pub(crate) fn save_conveyor(&self, store: &mut dyn StateStore) -> Result<(), String> {
        let items = self.items();
        let bytes = self.conveyor.save(|i| {
            ((i as usize) < items.len()).then(|| items.get(mw_items::ItemId(i)).key.clone())
        });
        store
            .write_state(CONVEYOR, &bytes)
            .map_err(|e| e.to_string())
    }

    pub(crate) fn load_conveyor(&mut self, store: &mut dyn StateStore) {
        match store.read_state(CONVEYOR) {
            Ok(Some(bytes)) => {
                if let Err(e) = self
                    .conveyor
                    .load(&bytes, |key| self.shop.items().id(key).map(|i| i.0))
                {
                    eprintln!("存档里的传送带读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的传送带读取失败，已跳过：{e}"),
        }
    }
}
