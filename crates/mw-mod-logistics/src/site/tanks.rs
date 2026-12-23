//! 世界里的储罐：每个储罐方块一份流体存储，拆掉时液体掉出，不凭空消失。
//!
//! 设计见 `docs/design/logistics/tiered-tanks.md`。储罐用物流库的 `Tank`，放在共享句柄里，
//! 窗口和管线拿到的是同一份。罐在第一次被用到时才建，不扫描区块。
//! 竖向连罐只是读取视图（[`Tanks::column_at`]）：每个罐仍有自己的存量，
//! 注入从最下面的罐往上填由接入的管线按这个视图做。

use mw_logistics::client::Shared;
use mw_logistics::store::Tank;
use mw_logistics::FluidId;
use mw_machine::Dropped;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, WorldEvent};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

/// 储罐方块的名字和单罐容量（毫升），由小到大。
pub(crate) const TANK_KINDS: [(&str, u32); 16] = [
    ("base:tank", 12_000),
    ("base:tank_t1", 36_000),
    ("base:tank_t2", 96_000),
    // 大容量储罐 t0 至 t7：256 升起，每升一档乘四（分片 logistics-misc-1，规则见
    // `mw_logistics::logistics_misc_1::mass_tank_capacity`）。
    ("base:mass_tank_t0", 256_000),
    ("base:mass_tank_t1", 1_024_000),
    ("base:mass_tank_t2", 4_096_000),
    ("base:mass_tank_t3", 16_384_000),
    ("base:mass_tank_t4", 65_536_000),
    ("base:mass_tank_t5", 262_144_000),
    ("base:mass_tank_t6", 1_048_576_000),
    ("base:mass_tank_t7", 4_194_304_000),
    // 分格储罐控制器（单方块近似）：一格单罐 100 升（分片 industry-misc 的 tank_cell_t1），
    // t1 至 t4 按 4、8、16、32 格计；只装一种流体，分格预留暂不建模。
    ("base:compartment_tank_controller_t1", 400_000),
    ("base:compartment_tank_controller_t2", 800_000),
    ("base:compartment_tank_controller_t3", 1_600_000),
    ("base:compartment_tank_controller_t4", 3_200_000),
    // 防爆罐（分片 logistics-misc-later）。
    (
        "base:tank_blast",
        mw_logistics::logistics_misc_later::BLAST_TANK_ML,
    ),
];

/// 一根连柱最多几个罐。
pub const COLUMN_MAX: usize = 8;

/// 连柱里的一格。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    /// 世界坐标。
    pub pos: BlockPos,
    /// 这一格里的液体种类和量。
    pub contents: Option<(FluidId, u32)>,
    /// 该格可容纳的毫升数。
    pub capacity: u32,
}

/// 按世界坐标维护储罐及其组成的连柱。
pub struct Tanks {
    /// 与底座容器共享的设备权限，组装宿主时绑定一次。
    pub ports: mw_logistics::logistics_x_later::Ports,
    kinds: Vec<(BlockId, u32)>,
    tanks: BTreeMap<BlockPos, Shared<Tank>>,
    /// 储罐域的页账本。
    pub(super) pages: mw_runtime::PageLedger,
}

impl Tanks {
    /// 从方块表提取本局可用的型号。
    pub fn new(registry: &dyn BlockRegistry) -> Self {
        Self {
            pages: Default::default(),
            ports: Default::default(),
            kinds: TANK_KINDS
                .iter()
                .filter_map(|&(name, cap)| registry.lookup(name).map(|b| (b, cap)))
                .collect(),
            tanks: BTreeMap::new(),
        }
    }

    /// 这个方块是不是储罐型号。
    pub fn is_tank_block(&self, block: BlockId) -> bool {
        self.kinds.iter().any(|k| k.0 == block)
    }

    /// 这一格是不是储罐方块。
    pub fn is_tank(&self, world: &World, pos: BlockPos) -> bool {
        self.capacity_of(world, pos).is_some()
    }

    fn capacity_of(&self, world: &World, pos: BlockPos) -> Option<u32> {
        let block = world.block(pos)?;
        self.kinds.iter().find(|k| k.0 == block).map(|k| k.1)
    }

    /// 这一格储罐的存储。方块是储罐但还没建过时现建一个空的；
    /// 原地升级后容量变了，液体保留。
    pub fn tank_at(&mut self, world: &World, pos: BlockPos) -> Option<Shared<Tank>> {
        let cap = self.capacity_of(world, pos)?;
        if let Some(t) = self.tanks.get(&pos) {
            let guard = t.read().unwrap_or_else(|e| e.into_inner());
            if guard.capacity() == cap {
                return Some(t.clone());
            }
            let kept = guard.contents();
            drop(guard);
            let mut fresh = Tank::new(cap);
            fresh.restore(kept);
            let t = Arc::new(RwLock::new(fresh));
            self.tanks.insert(pos, t.clone());
            return Some(t);
        }
        let t = Arc::new(RwLock::new(Tank::new(cap)));
        self.tanks.insert(pos, t.clone());
        Some(t)
    }

    /// 包含这一格的竖向连柱，自下而上。
    ///
    /// 竖向相邻、同型号的罐连在一起；空罐不能连通两种不同液体，遇到异种液体
    /// 或第九个罐时另起一柱。这一格不是储罐时为空。
    pub fn column_at(&mut self, world: &World, pos: BlockPos) -> Vec<Cell> {
        // 先把连柱里的罐都建出来，读取视图与只读版本共用同一套分组。
        let mut p = pos;
        while self.capacity_of(world, p).is_some() && world.block(p) == world.block(pos) {
            self.tank_at(world, p);
            p = BlockPos::new(p.x, p.y + 1, p.z);
        }
        self.peek_column(world, pos)
    }

    /// 与 [`Tanks::column_at`] 同一个连柱，但只读：没建过的罐按空罐算，不新建。
    /// 联机服务端回答窗口查询时用，查询不该改变工厂状态。
    pub fn peek_column(&self, world: &World, pos: BlockPos) -> Vec<Cell> {
        let Some(cap) = self.capacity_of(world, pos) else {
            return Vec::new();
        };
        let same = |p: BlockPos| {
            self.capacity_of(world, p) == Some(cap) && world.block(p) == world.block(pos)
        };
        let mut bottom = pos;
        while same(BlockPos::new(bottom.x, bottom.y - 1, bottom.z)) {
            bottom = BlockPos::new(bottom.x, bottom.y - 1, bottom.z);
        }
        let mut groups: Vec<Vec<Cell>> = vec![Vec::new()];
        let mut fluid: Option<FluidId> = None;
        let mut p = bottom;
        while same(p) {
            let contents = self
                .tanks
                .get(&p)
                .and_then(|t| t.read().unwrap_or_else(|e| e.into_inner()).contents());
            let full = groups.last().is_some_and(|g| g.len() >= COLUMN_MAX);
            let clash = matches!((fluid, contents), (Some(a), Some((b, _))) if a != b);
            if full || clash {
                groups.push(Vec::new());
                fluid = None;
            }
            if let Some((f, _)) = contents {
                fluid = Some(f);
            }
            groups.last_mut().expect("at least one group").push(Cell {
                pos: p,
                contents,
                capacity: cap,
            });
            p = BlockPos::new(p.x, p.y + 1, p.z);
        }
        groups
            .into_iter()
            .find(|g| g.iter().any(|c| c.pos == pos))
            .unwrap_or_default()
    }

    /// 方块变化：储罐被拆掉或换成别的方块时，里面的液体掉出，一毫升不丢。
    pub fn on_events(&mut self, world: &World, events: &[WorldEvent]) -> Vec<Dropped> {
        let mut drops = Vec::new();
        for event in events {
            let WorldEvent::BlockChanged { pos, .. } = *event else {
                continue;
            };
            if self.is_tank(world, pos) {
                continue;
            }
            let Some(t) = self.tanks.remove(&pos) else {
                continue;
            };
            let held = t.read().unwrap_or_else(|e| e.into_inner()).contents();
            if let Some(f) = held {
                drops.push(Dropped {
                    pos,
                    items: Vec::new(),
                    fluids: vec![f],
                });
            }
        }
        drops
    }

    /// 储罐搬家：`from` 的液体换到 `to`，等那里放上同样的罐时接着用。
    ///
    /// 旧罐倒空，还握着它的管线再注入也不会凭空多出来；管线随后按方块变化重接。
    pub fn haul(&mut self, from: BlockPos, to: BlockPos) {
        let Some(old) = self.tanks.remove(&from) else {
            return;
        };
        let mut old = old.write().unwrap_or_else(|e| e.into_inner());
        let mut tank = Tank::new(old.capacity());
        tank.restore(old.contents());
        old.drain(u32::MAX);
        self.restore(to, tank);
    }

    /// 记着液体的位置，搬走停放着的也算。
    pub fn positions(&self) -> impl Iterator<Item = BlockPos> + '_ {
        self.tanks.keys().copied()
    }

    /// 这一格记没记着液体。
    pub fn holds(&self, pos: BlockPos) -> bool {
        self.tanks.contains_key(&pos)
    }

    /// 停放在 `pos` 的罐不要了，液体一起倒掉。
    pub fn discard(&mut self, pos: BlockPos) {
        self.tanks.remove(&pos);
    }

    /// 已经建出来的罐数（没被用到过的罐不算）。
    pub fn built(&self) -> usize {
        self.tanks.len()
    }

    pub(crate) fn all(&self) -> &BTreeMap<BlockPos, Shared<Tank>> {
        &self.tanks
    }

    pub(crate) fn restore(&mut self, pos: BlockPos, tank: Tank) {
        self.tanks.insert(pos, Arc::new(RwLock::new(tank)));
    }
}
