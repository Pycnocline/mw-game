//! `/ring` 的现成大环：摆在哪、铺什么，单机和服务端共用。
//! 布置是绕圈的路、翻过边缘的横路、路灯和分四季的树，只用普通方块，都能挖掉。
use mw_physics::UniformGravity;
use mw_ring::{Cell, RingShape};
use mw_space_store::Space;
use mw_world::{BlockId, BlockPos, BlockRegistry};

/// 现成的大环摆在玩家北边多远，格。站在原地抬头看得见整座。
const AHEAD: f64 = 130.0;
/// 环底离玩家脚底的高度，格。
const CLEARANCE: f64 = 38.0;
/// 斜着朝向玩家：既看得见里外两面，太阳也照得进内侧。轴朝正北时环顶会一直挡着内侧。
const SLANT: f64 = std::f64::consts::FRAC_PI_4;
/// 表皮三层，从最上面一层起。
const SKIN: [&str; 3] = ["base:grass", "base:dirt", "base:stone"];

/// 要放在玩家北边的一座现成大环，标准轨道尺寸。
#[derive(Clone, Copy, Debug)]
pub struct GardenRing {
    /// 环心在世界里的位置。
    pub center: [f64; 3],
    /// 环轴的朝向，绕竖直轴转多少弧度。
    pub heading: f64,
    /// 转一圈多少秒。
    pub lap_seconds: f64,
    /// 表皮三层的方块，从最上面一层起。
    pub skin: [BlockId; 3],
}

impl GardenRing {
    /// 站在 `feet` 的人北边的那一座。
    ///
    /// # Errors
    ///
    /// 内容里缺少表皮的方块时返回缺哪个。
    pub fn ahead(feet: [f64; 3], registry: &dyn BlockRegistry) -> Result<Self, String> {
        let mut skin = [mw_world::AIR; 3];
        for (slot, name) in skin.iter_mut().zip(SKIN) {
            let id = registry.lookup(name);
            *slot = id.ok_or_else(|| format!("缺少方块 {name}"))?;
        }
        let shape = RingShape::standard();
        let rise = shape.radius() + shape.rim() + CLEARANCE;
        Ok(Self {
            center: [feet[0], feet[1] + rise, feet[2] - AHEAD],
            heading: SLANT,
            lap_seconds: shape.rated_period(UniformGravity::overworld().magnitude()),
            skin,
        })
    }
}

/// 在铺好表皮的标准大环上摆路、花草、树和路灯。
pub fn decorate(space: &mut Space, registry: &dyn BlockRegistry) {
    for (at, block) in cells(RingShape::standard(), registry) {
        space.set(at, block);
    }
}

/// 两面甲板各自从哪一列起。内侧在前。
const DECKS: [i32; 2] = [0, 40];
/// 路中心离甲板起点几列。
const ROAD: i32 = 10;
/// 隔多远一条横路，格。
const CROSSING: i32 = 80;
/// 隔多远一对路灯，格。
const LAMPS: i32 = 20;
/// 隔多远一棵树，格。
const TREES: i32 = 8;
/// 绕一圈依次是哪几种树。
const SEASONS: [[&str; 2]; 4] = [
    ["base:log", "base:leaves"],
    ["base:log_maple", "base:leaves_maple"],
    ["base:log_birch", "base:leaves_golden"],
    ["base:log_birch", "base:leaves_violet"],
];
const FLOWERS: [&str; 5] = [
    "base:flower_yellow",
    "base:flower_red",
    "base:flower_blue",
    "base:flower_rose",
    "base:fern",
];

/// 每格一个固定的随机数。
fn dice(a: i32, b: i32) -> u32 {
    let mut h = (a as u32).wrapping_mul(0x9e37_79b1) ^ (b as u32).wrapping_mul(0x85eb_ca6b);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h ^ (h >> 13)
}

struct Plot<'a> {
    shape: RingShape,
    registry: &'a dyn BlockRegistry,
    out: Vec<(BlockPos, BlockId)>,
}

impl Plot<'_> {
    /// 摆一格；内容里没有这种方块就空着。
    fn put(&mut self, [u, h, s]: [i32; 3], name: &str) {
        let c = self.shape.normalize(Cell { u, h, s });
        if let Some(id) = self.registry.lookup(name) {
            self.out.push((BlockPos::new(c.u, c.h, c.s), id));
        }
    }

    /// 立着的东西只放在甲板上，边缘是走路用的。
    fn plant(&mut self, at: [i32; 3], name: &str) {
        let [u, h, s] = at;
        if self.shape.buildable(Cell { u, h, s }) {
            self.put(at, name);
        }
    }

    fn roads(&mut self) {
        let (along, around) = (self.shape.along() as i32, self.shape.around() as i32);
        for u in 0..along {
            for s in DECKS.map(|d| d + ROAD) {
                (-1..=1).for_each(|w| self.put([u, -1, s + w], "base:deco_stone_brick"));
            }
        }
        for u in (0..along).step_by(CROSSING as usize) {
            for s in 0..around {
                (-1..=1).for_each(|w| self.put([u + w, -1, s], "base:deco_stone_brick"));
            }
        }
    }

    fn lamps(&mut self) {
        for u in (LAMPS / 2..self.shape.along() as i32).step_by(LAMPS as usize) {
            for s in DECKS.iter().flat_map(|d| [d + ROAD - 3, d + ROAD + 3]) {
                (0..3).for_each(|h| self.plant([u, h, s], "base:fence_wood"));
                self.plant([u, 3, s], "base:deco_lamp");
            }
        }
    }

    fn tree(&mut self, u: i32, s: i32, [log, leaves]: [&str; 2]) {
        let tall = 4 + (dice(u, s + 7) % 3) as i32;
        for h in tall - 2..=tall + 1 {
            let r: i32 = if h < tall { 2 } else { 1 };
            for (du, ds) in (-r..=r).flat_map(|a| (-r..=r).map(move |b| (a, b))) {
                // 去掉几个角，树冠才不方。
                let corner = du.abs() == r && ds.abs() == r;
                if !corner || dice(u + du, s + ds + h) % 3 == 0 {
                    self.plant([u + du, h, s + ds], leaves);
                }
            }
        }
        (0..tall).for_each(|h| self.plant([u, h, s], log));
    }

    fn green(&mut self) {
        let along = self.shape.along() as i32;
        for (u, deck) in (0..along).flat_map(|u| DECKS.map(|d| (u, d))) {
            let clear = (u + CROSSING / 2) % CROSSING - CROSSING / 2;
            if clear.abs() <= 1 {
                continue;
            }
            for side in 0..=2 * ROAD {
                let s = deck + side;
                let roll = dice(u, s) % 100;
                if (side - ROAD).abs() <= 3 || roll >= 22 {
                    continue;
                }
                let name = if roll < 4 {
                    FLOWERS[dice(s, u) as usize % FLOWERS.len()]
                } else {
                    "base:grass_tuft"
                };
                self.plant([u, 0, s], name);
            }
            if u % TREES == 0 && clear.abs() > 4 {
                let season = SEASONS[(u * SEASONS.len() as i32 / along) as usize];
                for (i, side) in [4, 2 * ROAD - 4].into_iter().enumerate() {
                    let r = dice(u / TREES, deck + i as i32);
                    if r % 4 != 0 {
                        let away = (r >> 4) as i32 % 3 - 1;
                        self.tree(u + (r >> 8) as i32 % 5 - 2, deck + side + away, season);
                    }
                }
            }
        }
    }
}

/// 整座环的布置，按先后摆：后面的盖掉前面的。
fn cells(shape: RingShape, registry: &dyn BlockRegistry) -> Vec<(BlockPos, BlockId)> {
    let mut plot = Plot {
        shape,
        registry,
        out: Vec::new(),
    };
    plot.roads();
    plot.green();
    plot.lamps();
    plot.out
}
