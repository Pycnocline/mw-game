//! 粗网格读方块用的邻域：目标区块和它的 26 个邻居，用到哪块才解开哪块。
//!
//! 一个粗格要看几十格方块，相邻粗格又反复看同一批。逐格问世界每次都要查哈希表、再查方块表；
//! 这里把每种方块在远景里的样子各算一次，之后只是按下标取。

use std::cell::{OnceCell, RefCell};

use crate::block::{BlockId, BlockRegistry, AIR};
use crate::chunk::Chunk;
use crate::coords::{BlockPos, ChunkPos, LocalPos, CHUNK_VOLUME};
use crate::world::BlockAccess;

/// 远景关心的方块性质，一位一种。前四种看方块本身，后五种看它在远景里算什么（见 [`Far::seen`]）。
pub(crate) mod trait_bit {
    /// 看得见。
    pub(crate) const VISIBLE: u16 = 1;
    /// 不透明。
    pub(crate) const OPAQUE: u16 = 1 << 1;
    /// 液体。
    pub(crate) const LIQUID: u16 = 1 << 2;
    /// 半透明的整方块，且不是液体：冰、玻璃。
    pub(crate) const PANE: u16 = 1 << 3;
    /// 进远景：看得见，又不是花草。
    pub(crate) const FAR: u16 = 1 << 4;
    /// 远景里不透明。
    pub(crate) const FAR_OPAQUE: u16 = 1 << 5;
    /// 远景里是液体。
    pub(crate) const FAR_LIQUID: u16 = 1 << 6;
    /// 远景里半透明。
    pub(crate) const FAR_CLEAR: u16 = 1 << 7;
    /// 远景里随风摆动。
    pub(crate) const FAR_WAVING: u16 = 1 << 8;
}
use trait_bit as bit;

/// 一格方块在远景里的样子。
#[derive(Clone, Copy, Debug)]
pub(crate) struct Far {
    /// 世界里的方块，没载入算空气。
    pub(crate) id: BlockId,
    /// 远景里算什么方块。含水植物按水算，免得水面上缺一块。
    pub(crate) seen: BlockId,
    bits: u16,
}

impl Far {
    fn new(r: &dyn BlockRegistry, id: BlockId) -> Far {
        let seen = r.submerged_in(id).unwrap_or(id);
        let pane = r.is_translucent(id) && !r.is_partial(id) && !r.is_liquid(id);
        let bits = [
            (r.is_visible(id), bit::VISIBLE),
            (r.is_opaque(id), bit::OPAQUE),
            (r.is_liquid(id), bit::LIQUID),
            (pane, bit::PANE),
            (crate::cross_mesh::seen_far(r, seen), bit::FAR),
            (r.is_opaque(seen), bit::FAR_OPAQUE),
            (r.is_liquid(seen), bit::FAR_LIQUID),
            (r.is_translucent(seen), bit::FAR_CLEAR),
            (r.is_waving(seen), bit::FAR_WAVING),
        ];
        let bits = bits.iter().filter(|b| b.0).fold(0, |all, b| all | b.1);
        Far { id, seen, bits }
    }

    /// 是否具备 `wanted` 里的任何一种性质。
    #[inline]
    pub(crate) fn is(&self, wanted: u16) -> bool {
        self.bits & wanted != 0
    }
}

/// 解开的一个区块。
pub(crate) struct Slot {
    /// 各调色板项的样子。
    looks: Vec<Far>,
    /// 逐格的调色板下标，整块同一种方块时没有。
    cells: Option<Box<[u16; CHUNK_VOLUME]>>,
}

impl Slot {
    fn new(r: &dyn BlockRegistry, chunk: &Chunk) -> Slot {
        let looks = chunk.palette().iter().map(|&id| Far::new(r, id)).collect();
        let cells = chunk.uniform().is_none().then(|| {
            let mut cells = Box::new([0u16; CHUNK_VOLUME]);
            for (r, row) in cells.chunks_exact_mut(16).enumerate() {
                row.copy_from_slice(&chunk.palette_row(r));
            }
            cells
        });
        Slot { looks, cells }
    }

    /// 整块同一种方块时返回它。
    pub(crate) fn uniform(&self) -> Option<Far> {
        self.cells.is_none().then(|| self.looks[0])
    }

    #[inline]
    pub(crate) fn at(&self, p: LocalPos) -> Far {
        let code = self.cells.as_ref().map_or(0, |c| c[p.index()]);
        self.looks[code as usize]
    }
}

/// 目标区块周围 3×3×3 个区块。范围外、或视图给不出区块引用的地方照旧逐格问世界。
pub(crate) struct Near<'a> {
    pub(crate) world: &'a dyn BlockAccess,
    pub(crate) registry: &'a dyn BlockRegistry,
    corner: ChunkPos,
    slots: [OnceCell<Option<Slot>>; 27],
    /// 逐格问到过的方块。种类很少，顺着找就行。
    asked: RefCell<Vec<Far>>,
}

impl<'a> Near<'a> {
    pub(crate) fn new(
        world: &'a dyn BlockAccess,
        registry: &'a dyn BlockRegistry,
        home: ChunkPos,
    ) -> Near<'a> {
        Near {
            world,
            registry,
            corner: ChunkPos::new(home.x - 1, home.y - 1, home.z - 1),
            slots: [const { OnceCell::new() }; 27],
            asked: RefCell::default(),
        }
    }

    /// `c` 解开后的内容；不在范围里或拿不到引用时为 `None`。
    #[inline]
    pub(crate) fn slot(&self, c: ChunkPos) -> Option<&Slot> {
        let [x, y, z] = [
            c.x - self.corner.x,
            c.y - self.corner.y,
            c.z - self.corner.z,
        ];
        if [x, y, z].iter().any(|v| !(0..3).contains(v)) {
            return None;
        }
        let slot = &self.slots[(y * 9 + z * 3 + x) as usize];
        let open = || match self.world.chunk_ref(c) {
            Some(chunk) => Some(Slot::new(self.registry, chunk)),
            None => {
                let air = self.world.is_uniform_air(c);
                air.then(|| Slot::new(self.registry, &Chunk::filled(AIR)))
            }
        };
        slot.get_or_init(open).as_ref()
    }

    /// 世界坐标 `p` 处的方块。
    #[inline]
    pub(crate) fn at(&self, p: BlockPos) -> Far {
        match self.slot(p.chunk()) {
            Some(slot) => slot.at(p.local()),
            None => self.ask(p),
        }
    }

    fn ask(&self, p: BlockPos) -> Far {
        let id = self.world.block(p).unwrap_or(AIR);
        let mut asked = self.asked.borrow_mut();
        if let Some(known) = asked.iter().find(|k| k.id == id) {
            return *known;
        }
        let far = Far::new(self.registry, id);
        asked.push(far);
        far
    }

    /// `home` 和贴着它的六个区块全是不透明方块：里外都被埋住，一个面也露不出来。
    pub(crate) fn buried(&self, home: ChunkPos) -> bool {
        let sides = crate::coords::Face::ALL.into_iter().map(|f| {
            let [x, y, z] = f.axes().0;
            ChunkPos::new(home.x + x, home.y + y, home.z + z)
        });
        std::iter::once(home).chain(sides).all(|c| {
            self.world.chunk_ref(c).is_some_and(|chunk| {
                let solid = bit::FAR | bit::FAR_OPAQUE;
                let mut kinds = chunk.present().map(|id| Far::new(self.registry, id));
                kinds.all(|k| k.bits & solid == solid)
            })
        })
    }
}
