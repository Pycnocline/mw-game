//! 看到过什么：按区块找出有用的方块，只有露在外面、而且从眼睛能直接看见的才算“知道”。

use crate::sight::{center, note, open_side, sight};
use glam::Vec3;
use mw_play::VoxelGame;
use mw_world::{BlockId, BlockPos, BlockRegistry, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// 六个邻格。
pub const SIDES: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// 见闻。
pub struct Sense {
    /// 要留意的方块。
    wanted: BTreeSet<BlockId>,
    /// 露在外面、还没确认看见的，按区块存。
    hidden: HashMap<[i32; 3], Vec<BlockPos>>,
    /// 同上，只存矿：矿少而要紧，单独核对，免得被满地的草石挤掉。
    veins: HashMap<[i32; 3], Vec<BlockPos>>,
    ores: BTreeSet<BlockId>,
    /// 看见过的，按方块分。
    seen: BTreeMap<BlockId, BTreeSet<[i32; 3]>>,
    /// 去过却够不着的，不再去。
    pub barred: BTreeSet<[i32; 3]>,
    /// 为每种方块出去找过几趟。
    pub trips: BTreeMap<BlockId, u32>,
    /// 挖到过这种方块的水平位置。
    pub clues: BTreeMap<BlockId, Vec<[i32; 2]>>,
    /// 走过的地方：32 格见方一块，地面记作第 9 层，地下按 16 格一层。
    pub been: BTreeSet<[i32; 3]>,
    frame: u32,
}

fn chunk_of(p: BlockPos) -> [i32; 3] {
    [p.x, p.y, p.z].map(|v| v.div_euclid(CHUNK_SIZE))
}

impl Sense {
    /// 留意能掉东西的地面方块和矿。遍地都是的石头泥土不记，随手就有。
    pub fn new(game: &VoxelGame) -> Self {
        let blocks = game.registry();
        let wanted = (0..blocks.len())
            .map(|i| BlockId(i as u32))
            .filter(|&id| {
                blocks.def(id).is_some_and(|d| {
                    let n = d.name.trim_start_matches("base:");
                    n.starts_with("ore_")
                        || n == "log"
                        || n.starts_with("log_")
                        || matches!(
                            n,
                            "sand"
                                | "clay"
                                | "stone"
                                | "shrub"
                                | "grass_tuft"
                                | "tall_grass"
                                | "fern"
                                | "dry_tuft"
                                | "snow_tuft"
                                | "reed"
                                | "cattail"
                                | "grass"
                                | "gravel"
                                | "dirt"
                        )
                })
            })
            .collect();
        let ores = (0..blocks.len())
            .map(|i| BlockId(i as u32))
            .filter(|&id| {
                blocks
                    .def(id)
                    .is_some_and(|d| d.name.starts_with("base:ore_"))
            })
            .collect();
        Self {
            wanted,
            ores,
            veins: HashMap::new(),
            hidden: HashMap::new(),
            seen: BTreeMap::new(),
            barred: BTreeSet::new(),
            trips: BTreeMap::new(),
            clues: BTreeMap::new(),
            been: BTreeSet::new(),
            frame: 0,
        }
    }

    /// 每帧调用：隔几帧扫一个附近还没扫过的区块，再核对一批视线。
    pub fn look(&mut self, game: &VoxelGame) {
        self.frame += 1;
        if !self.frame.is_multiple_of(4) {
            return;
        }
        let p = game.player();
        let eye = p.body.pos.as_vec3() + Vec3::Y * p.cfg.eye_height;
        let home = chunk_of(BlockPos::new(eye.x as i32, eye.y as i32, eye.z as i32));
        self.been.insert(patch(p.body.pos.as_vec3()));
        let mut left = 6;
        'scan: for r in 0i32..=4 {
            for x in -r..=r {
                for y in -r.min(2)..=r.min(2) {
                    for z in -r..=r {
                        let c = [home[0] + x, home[1] + y, home[2] + z];
                        if x.abs().max(z.abs()).max(y.abs()) != r || self.hidden.contains_key(&c) {
                            continue;
                        }
                        if self.scan(game, c) {
                            left -= 1;
                            if left == 0 {
                                break 'scan;
                            }
                        }
                    }
                }
            }
        }
        let turn = self.frame as i32 / 4;
        sight(&mut self.veins, &mut self.seen, game, eye, home, turn);
        sight(&mut self.hidden, &mut self.seen, game, eye, home, turn);
    }

    fn scan(&mut self, game: &VoxelGame, c: [i32; 3]) -> bool {
        let at = BlockPos::new(c[0] * CHUNK_SIZE, c[1] * CHUNK_SIZE, c[2] * CHUNK_SIZE);
        let corners = [
            [-1, 0, 0],
            [16, 0, 0],
            [0, -1, 0],
            [0, 16, 0],
            [0, 0, -1],
            [0, 0, 16],
            [0, 0, 0],
        ];
        if corners.iter().any(|d| game.block(at.offset(*d)).is_none()) {
            return false;
        }
        let (mut list, mut veins) = (Vec::new(), Vec::new());
        for i in 0..16 {
            for j in 0..16 {
                for k in 0..16 {
                    let p = at.offset([i, j, k]);
                    let Some(b) = game.block(p).filter(|b| self.wanted.contains(b)) else {
                        continue;
                    };
                    if open_side(game, p).is_some() {
                        if self.ores.contains(&b) {
                            veins.push(p)
                        } else {
                            list.push(p)
                        }
                    }
                }
            }
        }
        self.hidden.insert(c, list);
        self.veins.insert(c, veins);
        true
    }

    /// 挖开 `p` 之后，露出来的邻格就在眼前，直接算看见。
    pub fn opened(&mut self, game: &VoxelGame, p: BlockPos) {
        for d in SIDES {
            let q = p.offset(d);
            if game.block(q).is_some_and(|b| self.wanted.contains(&b)) {
                note(&mut self.seen, game, q);
            }
        }
    }

    /// 这种方块看见过几块。
    pub fn count(&self, block: BlockId) -> usize {
        self.seen.get(&block).map_or(0, BTreeSet::len)
    }

    /// 已知的这种方块里离 `from` 最近的几块。已经没了的顺手忘掉。
    pub fn known(
        &mut self,
        game: &VoxelGame,
        block: BlockId,
        from: Vec3,
        most: usize,
    ) -> Vec<BlockPos> {
        let Some(set) = self.seen.get_mut(&block) else {
            return Vec::new();
        };
        set.retain(|p| {
            game.block(BlockPos::new(p[0], p[1], p[2]))
                .is_none_or(|b| b == block)
        });
        let mut list: Vec<BlockPos> = set
            .iter()
            .filter(|p| !self.barred.contains(*p))
            .map(|p| BlockPos::new(p[0], p[1], p[2]))
            .collect();
        list.sort_by(|a, b| {
            center(*a)
                .distance_squared(from)
                .total_cmp(&center(*b).distance_squared(from))
        });
        list.truncate(most);
        list
    }
}

/// 这个位置算在哪一块。
pub fn patch(p: Vec3) -> [i32; 3] {
    let y = if p.y >= 60.0 { 9 } else { p.y as i32 / 16 };
    [(p.x / 32.0).floor() as i32, y, (p.z / 32.0).floor() as i32]
}
