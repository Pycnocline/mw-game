//! 加工与供电方块状态的存取。

use super::Workshop;
use mw_items::ItemId as Item;
use mw_items::ItemRegistry;
use mw_machine::{ItemId, ItemNames, MachinesSave, PowerSave};
use mw_runtime::{StateStore, StoreError};

struct Names<'a>(&'a ItemRegistry);

impl ItemNames for Names<'_> {
    fn name(&self, id: ItemId) -> Option<String> {
        ((id as usize) < self.0.len()).then(|| self.0.get(Item(id)).key.clone())
    }

    fn id(&self, name: &str) -> Option<ItemId> {
        self.0.id(name).map(|i| i.0)
    }
}

impl Workshop {
    /// 按名称和方块坐标保存加工状态与发电机、电池的旧存档域。
    pub fn save_blocks(&mut self, store: &mut dyn StateStore) -> Vec<(String, StoreError)> {
        let names = Names(&self.items);
        let machines = MachinesSave {
            factory: &mut self.factory,
            names: &names,
        };
        // 两个域各借一次工厂：先存机器，再存电力。按代提交的存储按页写出。
        let mut failed = self.pages.save_machines(store, &machines);
        let power = PowerSave {
            factory: &mut self.factory,
        };
        failed.extend(self.pages.save_power(store, &power));
        failed.extend(self.save_wires(store));
        failed
    }
    /// 区块加载之前读取旧域，等待相应的方块到位。
    pub fn load_blocks(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let names = Names(&self.items);
        let mut machines = MachinesSave {
            factory: &mut self.factory,
            names: &names,
        };
        let mut problems = self.pages.load_machines(store, &mut machines);
        let mut power = PowerSave {
            factory: &mut self.factory,
        };
        problems.extend(self.pages.load_power(store, &mut power));
        problems.extend(self.load_wires(store));
        problems
    }
}
