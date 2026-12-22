//! 世界里的箱子：每个箱子方块一份物品存储，右键打开，拆掉时物品全部掉出。
//!
//! 箱子用物流库的 `Chest`，放在共享句柄里，窗口和管线拿到的是同一份；第一次被用到时才建，不用扫描区块。

use super::tanks::Tanks;
use mw_logistics::changes::ChangeList;
use mw_logistics::client::Shared;
use mw_logistics::store::Chest;
use mw_machine::Dropped;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, WorldEvent};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

pub use super::chest_access::{ChestAccess, DeviceOpen};

/// 普通箱子的格数。
pub const CHEST_SLOTS: usize = 27;
/// 箱子方块的名字和格数，由小到大。更大的型号用更好的材料做，格数止于设计里的上限。
pub(crate) const CHEST_KINDS: [(&str, usize); 19] = [
    ("base:chest", CHEST_SLOTS),
    // 漏斗的五个朝向。
    ("base:hopper", 5),
    ("base:hopper_east", 5),
    ("base:hopper_south", 5),
    ("base:hopper_west", 5),
    ("base:hopper_floor", 5),
    ("base:chest_copper", 36),
    ("base:chest_iron", 54),
    // 物流分片的三档箱（分片 logistics-misc-2）。
    ("base:chest_t1", 36),
    ("base:chest_t2", 54),
    ("base:chest_t3", 72),
    // 订单入库口：单档 72 格，存取和箱子一样（设计：logistics/content.md 第 12 节）。
    ("base:warehouse", 72),
    // 后期容器（分片 logistics-misc-later）：吸物箱、展示箱与防爆柜，格数取自规则模块常量。
    (
        "base:chest_vacuum",
        mw_logistics::logistics_misc_later::VACUUM_SLOTS,
    ),
    (
        "base:chest_display",
        mw_logistics::logistics_misc_later::DISPLAY_SLOTS,
    ),
    (
        "base:chest_blast",
        mw_logistics::logistics_misc_later::BLAST_CHEST_SLOTS,
    ),
    // 缓冲箱 t0 至 t3：格数是 64 件一组的组数（1、2、4、9），排出见 `buffers.rs`。
    ("base:buffer_chest_t0", 1),
    ("base:buffer_chest_t1", 2),
    ("base:buffer_chest_t2", 4),
    ("base:buffer_chest_t3", 9),
];

/// 抽屉柜方块的名字、格数与每格容量（分片 logistics-drawers 与 logistics-drawers-later）。
///
/// 抽屉柜就是每格容量独立于物品堆叠上限的箱子：管线、窗口、存档、拆毁掉落都走箱子的路径。
/// 加深件让每格多一份基础容量，最多三个，由后续步骤接入。
pub(crate) fn drawer_kinds() -> [(&'static str, usize, u32); 6] {
    use mw_logistics::logistics_drawers::base_capacity;
    use mw_logistics::logistics_drawers_later::slim_base_capacity;
    let std = |n| base_capacity(n).expect("标准柜格数");
    let slim = |n| slim_base_capacity(n).expect("薄型柜格数");
    [
        ("base:drawer_1", 1, std(1)),
        ("base:drawer_2", 2, std(2)),
        ("base:drawer_4", 4, std(4)),
        ("base:drawer_slim_2", 2, slim(2)),
        ("base:drawer_slim_4", 4, slim(4)),
        // 换算抽屉：一格，按小件计；服务端暂按普通抽屉存放，不做换算。
        ("base:drawer_convert", 1, 2_304),
    ]
}

/// 缓冲箱的方块名前缀；后面接档位 0 到 3。
pub const BUFFER_PREFIX: &str = "base:buffer_chest_t";

/// 注册表里有的缓冲箱方块和档位。
pub fn buffer_kinds(registry: &dyn BlockRegistry) -> Vec<(BlockId, u8)> {
    (0..4u8)
        .filter_map(|t| {
            registry
                .lookup(&format!("{BUFFER_PREFIX}{t}"))
                .map(|b| (b, t))
        })
        .collect()
}

/// 已建过存储的抽屉柜，按坐标升序。
pub(super) type Roster = Arc<RwLock<BTreeMap<BlockPos, Shared<Chest>>>>;

/// 当前加载和停放的箱体与储罐。
pub struct Containers {
    /// 各箱子方块和它的格数；注册表里没有的型号不在其中。
    kinds: Vec<(BlockId, usize)>,
    pub(super) vacuum: Option<BlockId>,
    /// 宿主提供的控制器专用设备：方块编号和按坐标开句柄的函数。
    pub(super) device: Option<(BlockId, super::chest_access::DeviceOpen)>,
    /// 联柜器方块。
    pub(super) hub: Option<BlockId>,
    pub(super) relay: Option<BlockId>,
    /// 管线接过的联柜器位置，用来稳定地给出端点身份。
    pub(super) hubs_seen: std::collections::BTreeSet<BlockPos>,
    /// 抽屉柜型号：方块、格数、每格容量。
    pub(super) drawers: Vec<(BlockId, usize, u32)>,
    /// 每格最多放多少，取物品表里最大的堆叠，免得管线放进去的东西被截断。
    limit: u32,
    /// 缓冲箱方块和它的档位。
    pub(super) buffers: Vec<(BlockId, u8)>,
    pub(super) chests: BTreeMap<BlockPos, Shared<Chest>>,
    /// 抽屉柜名册，联柜器端点实时读它。
    pub(super) roster: Roster,
    /// 内容变过或新建的箱子。
    changed: ChangeList,
    /// 储罐，和箱子同一个入口。
    pub(crate) tanks: Tanks,
}

impl Containers {
    /// 从方块表提取本局可用的型号。
    pub fn new(registry: &dyn BlockRegistry, stack_limit: u32) -> Self {
        Self {
            vacuum: registry.lookup("base:chest_vacuum"),
            hub: registry.lookup("base:drawer_hub"),
            relay: registry.lookup("base:drawer_hub_relay"),
            device: None,
            hubs_seen: Default::default(),
            kinds: CHEST_KINDS
                .iter()
                .filter_map(|&(name, n)| registry.lookup(name).map(|b| (b, n)))
                .collect(),
            drawers: drawer_kinds()
                .iter()
                .filter_map(|&(name, n, cap)| registry.lookup(name).map(|b| (b, n, cap)))
                .collect(),
            limit: stack_limit.max(1),
            buffers: buffer_kinds(registry),
            chests: BTreeMap::new(),
            roster: Roster::default(),
            changed: ChangeList::default(),
            tanks: Tanks::new(registry),
        }
    }

    /// 这个方块是不是箱子或储罐型号，只看方块不看位置。
    pub fn is_container_block(&self, block: BlockId) -> bool {
        self.kinds.iter().any(|k| k.0 == block)
            || self.drawers.iter().any(|k| k.0 == block)
            || self.tanks.is_tank_block(block)
    }

    /// 这一格是不是箱子方块。
    pub fn is_chest(&self, world: &World, pos: BlockPos) -> bool {
        self.slots_of(world, pos).is_some()
    }

    /// 这一格是箱子方块时，它应有多少格。
    fn slots_of(&self, world: &World, pos: BlockPos) -> Option<(usize, u32)> {
        let block = world.block(pos)?;
        let chest = self.kinds.iter().find(|k| k.0 == block);
        let drawer = self.drawers.iter().find(|k| k.0 == block);
        chest
            .map(|k| (k.1, self.limit))
            .or(drawer.map(|k| (k.1, k.2)))
    }

    /// 这一格箱子的存储。方块是箱子但还没建过存储时现建一个空的。
    pub fn chest_at(&mut self, world: &World, pos: BlockPos) -> Option<Shared<Chest>> {
        if let Some(c) = self.chests.get(&pos) {
            return Some(c.clone());
        }
        let (slots, limit) = self.slots_of(world, pos)?;
        let drawer = self.is_drawer_at(world, pos);
        Some(self.install(pos, Chest::new(slots, limit).with_unique_kind(drawer)))
    }

    /// 方块变化：箱子被拆掉或换成别的方块时，里面的东西全部掉出，一件不丢。
    pub fn on_events(&mut self, world: &World, events: &[WorldEvent]) -> Vec<Dropped> {
        let mut drops = self.tanks.on_events(world, events);
        for event in events {
            let WorldEvent::BlockChanged { pos, .. } = *event else {
                continue;
            };
            if self.is_chest(world, pos) || !self.chests.contains_key(&pos) {
                continue;
            }
            let Some(chest) = self.chests.remove(&pos) else {
                continue;
            };
            let mut roster = self.roster.write().unwrap_or_else(|e| e.into_inner());
            roster.remove(&pos);
            drop(roster);
            let items: Vec<(u32, u32)> = chest
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .slots()
                .iter()
                .flatten()
                .map(|s| (s.item, s.count))
                .collect();
            if !items.is_empty() {
                drops.push(Dropped {
                    pos,
                    items,
                    fluids: Vec::new(),
                });
            }
        }
        drops
    }

    /// 储罐的只读视图。
    pub fn tanks_ref(&self) -> &Tanks {
        &self.tanks
    }

    /// 储罐的持有者：窗口和管线从这里拿到同一份液体存储。
    pub fn tanks(&mut self) -> &mut Tanks {
        &mut self.tanks
    }

    /// 已建过存储的箱子（管线接过的和打开过的）及其共享句柄，按坐标升序。
    pub fn cached_chests(&self) -> Vec<(BlockPos, Shared<Chest>)> {
        self.chests.iter().map(|(p, c)| (*p, c.clone())).collect()
    }

    /// 已建过存储的箱子有多少。
    pub fn cached_count(&self) -> usize {
        self.chests.len()
    }

    /// 某处已建过存储的箱子。
    pub fn cached_chest(&self, pos: BlockPos) -> Option<&Shared<Chest>> {
        self.chests.get(&pos)
    }

    /// 取走上次以来新建的和内容变过的箱子位置，次序不定。只供一个读取方使用。
    pub fn take_changed(&self) -> Vec<BlockPos> {
        let at = self.changed.drain().into_iter();
        at.map(|[x, y, z]| BlockPos::new(x, y, z)).collect()
    }

    fn install(&mut self, pos: BlockPos, mut chest: Chest) -> Shared<Chest> {
        self.changed.track(&mut chest, [pos.x, pos.y, pos.z]);
        let chest = Arc::new(RwLock::new(chest));
        self.chests.insert(pos, chest.clone());
        let mut roster = self.roster.write().unwrap_or_else(|e| e.into_inner());
        if chest.read().is_ok_and(|c| c.is_unique_kind()) {
            roster.insert(pos, chest.clone());
        } else {
            roster.remove(&pos);
        }
        chest
    }

    /// 每格最多放多少。
    pub fn stack_limit(&self) -> u32 {
        self.limit
    }

    pub(crate) fn chests(&self) -> &BTreeMap<BlockPos, Shared<Chest>> {
        &self.chests
    }

    pub(crate) fn restore(&mut self, pos: BlockPos, chest: Chest) {
        self.install(pos, chest);
    }

    pub(crate) fn limit(&self) -> u32 {
        self.limit
    }
}

#[cfg(test)]
mod later_kinds {
    use super::*;
    use crate::site::tanks::Tanks;
    use mw_world::{BlockDef, Registry};

    #[test]
    fn later_chests_and_blast_tank_are_containers() {
        let mut reg = Registry::new();
        for (name, _) in CHEST_KINDS {
            reg.register(BlockDef::solid(name, 1)).unwrap();
        }
        reg.register(BlockDef::solid("base:tank_blast", 1)).unwrap();
        let c = Containers::new(&reg, 64);
        let t = Tanks::new(&reg);
        for (name, slots) in [
            ("base:chest_vacuum", 27),
            ("base:chest_display", 24),
            ("base:chest_blast", 54),
        ] {
            let id = reg.lookup(name).unwrap();
            assert!(c.is_container_block(id), "{name}");
            assert_eq!(c.kinds.iter().find(|k| k.0 == id).map(|k| k.1), Some(slots));
        }
        assert!(t.is_tank_block(reg.lookup("base:tank_blast").unwrap()));
    }
}
