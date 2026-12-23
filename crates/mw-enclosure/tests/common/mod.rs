use mw_world::{coord, BlockAccess, BlockId, BlockPos, AIR};
use std::collections::HashMap;

use mw_enclosure::{check, Formed, Limits, Shell, Verdict};

pub const WALL: BlockId = BlockId(1);
pub const DOOR_CLOSED: BlockId = BlockId(2);
pub const DOOR_OPEN: BlockId = BlockId(3);
pub const MACHINE: BlockId = BlockId(4);

pub fn classify(id: BlockId) -> Shell {
    match id {
        WALL => Shell::Wall,
        DOOR_CLOSED | DOOR_OPEN => Shell::Door,
        _ => Shell::Open,
    }
}

#[derive(Default)]
pub struct Grid {
    pub set: HashMap<BlockPos, BlockId>,
    pub unloaded_x: Option<i32>,
}

impl BlockAccess for Grid {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        if self.unloaded_x.is_some_and(|x| pos.x >= coord(x)) {
            return None;
        }
        Some(self.set.get(&pos).copied().unwrap_or(AIR))
    }
}

pub fn p(x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos::new(coord(x), coord(y), coord(z))
}

impl Grid {
    pub fn put(&mut self, pos: BlockPos, id: BlockId) {
        self.set.insert(pos, id);
    }

    /// 空心盒：内部 `0..w`、`0..h`、`0..d`（相对 `o`），外面包一层墙。
    pub fn boxed(&mut self, o: BlockPos, w: i32, h: i32, d: i32) {
        for x in -1..=w {
            for y in -1..=h {
                for z in -1..=d {
                    let shell = x == -1 || x == w || y == -1 || y == h || z == -1 || z == d;
                    if shell {
                        self.put(o.offset([x, y, z]), WALL);
                    }
                }
            }
        }
    }

    pub fn check(&self, seed: BlockPos) -> Verdict {
        check(self, classify, seed, Limits::default())
    }

    pub fn formed(&self, seed: BlockPos) -> Formed {
        match self.check(seed) {
            Verdict::Formed(f) => f,
            other => panic!("expected formed, got {other:?}"),
        }
    }
}
