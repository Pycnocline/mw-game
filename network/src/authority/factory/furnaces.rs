//! 控制器眼里的服务端熔炉：执行前把容器域里的槽位抄进镜像，执行后把改动写回。
//! 熔炉是按时间补算的，改槽位之前必须先补算到当前时刻，所以只开放调用方补算过的那些。

use mw_items::ItemStack;
use mw_mod_containers::{Containers as Server, FurnacePort, FurnaceRules, FurnaceSlots};
use mw_mod_logistics::site::Containers;
use mw_world::{BlockId, BlockPos};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, RwLock};

type Slots = Arc<RwLock<Vec<Option<ItemStack>>>>;
type Opened = Arc<Mutex<BTreeMap<[i32; 3], Slots>>>;

struct Mirror(Slots);

impl FurnaceSlots for Mirror {
    fn read(&self) -> Vec<Option<ItemStack>> {
        self.0.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn write(&mut self, slot: usize, stack: Option<ItemStack>) {
        let mut slots = self.0.write().unwrap_or_else(|e| e.into_inner());
        if let Some(s) = slots.get_mut(slot) {
            *s = stack;
        }
    }
}

#[derive(Default)]
pub(super) struct Furnaces {
    /// 控制器打开过的熔炉。
    opened: Opened,
    /// 这一步已经补算过、可以读写的位置。
    ready: BTreeSet<[i32; 3]>,
    /// 抄进镜像时的内容，用来认出改动。
    before: BTreeMap<[i32; 3], Vec<Option<ItemStack>>>,
}

impl Furnaces {
    /// 让 `containers` 认得熔炉方块。
    pub(super) fn install(
        &self,
        containers: &mut Containers,
        block: BlockId,
        rules: Arc<FurnaceRules>,
    ) {
        let opened = self.opened.clone();
        containers.set_device(
            block,
            Box::new(move |pos: BlockPos| {
                let mut opened = opened.lock().unwrap_or_else(|e| e.into_inner());
                let slots = opened.entry([pos.x, pos.y, pos.z]).or_default().clone();
                FurnacePort::new(Mirror(slots), rules.clone()).into_shared()
            }),
        );
    }

    /// 这一步要用到的熔炉；调用方逐个补算后才能执行工厂。
    pub(super) fn begin(&mut self) -> Vec<[i32; 3]> {
        let opened = self.opened.lock().unwrap_or_else(|e| e.into_inner());
        self.ready = opened.keys().copied().collect();
        self.ready.iter().copied().collect()
    }

    pub(super) fn refresh(&mut self, server: &Server) {
        self.before.clear();
        let opened = self.opened.lock().unwrap_or_else(|e| e.into_inner());
        for (&pos, mirror) in opened.iter() {
            let real = server
                .get(pos)
                .filter(|c| c.is_furnace() && self.ready.contains(&pos));
            let slots = real.map_or_else(Vec::new, |c| c.slots().to_vec());
            if !slots.is_empty() {
                self.before.insert(pos, slots.clone());
            }
            *mirror.write().unwrap_or_else(|e| e.into_inner()) = slots;
        }
    }

    /// 写回改过的熔炉，返回是否改过。
    pub(super) fn write_back(&mut self, server: &mut Server) -> bool {
        let opened = self.opened.lock().unwrap_or_else(|e| e.into_inner());
        let mut touched = false;
        for (pos, before) in std::mem::take(&mut self.before) {
            let Some(mirror) = opened.get(&pos) else {
                continue;
            };
            let now = mirror.read().unwrap_or_else(|e| e.into_inner()).clone();
            if now != before {
                server.set_slots(pos, now);
                touched = true;
            }
        }
        touched
    }
}
