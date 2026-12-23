//! 把固定地图铺进区块。结果只由坐标决定，与区块生成顺序无关。

use crate::map::*;
use mw_world::{BlockId, BlockRegistry};
use mw_worldgen::{ChunkAccess, GenCtx, Stage};

/// 铺地图要用到的全部方块名；生成器的编号表里缺哪个就按名字补哪个。
pub const STAGE_BLOCKS: [&str; 9] = [
    "base:stone",
    "base:planks",
    "base:water",
    DEPOT,
    PUMP,
    LOCKER,
    LAMP_OFF,
    LAMP_ON,
    SLUICE,
];

/// 地图用到的方块编号。
#[derive(Clone, Copy, Debug)]
pub struct DistrictBlocks {
    road: BlockId,
    wall: BlockId,
    roof: BlockId,
    post: BlockId,
    water: BlockId,
    depot: BlockId,
    pump: BlockId,
    locker: BlockId,
    lamp: BlockId,
    sluice: BlockId,
}

impl DistrictBlocks {
    /// 按名字取编号；缺任何一个都报错，免得生成出缺件的地图。
    pub fn resolve(registry: &dyn BlockRegistry) -> Result<Self, String> {
        let id = |name: &str| {
            registry
                .lookup(name)
                .ok_or_else(|| format!("废城地图缺方块 {name}"))
        };
        Ok(Self {
            road: id("base:stone")?,
            wall: id("base:planks")?,
            roof: id("base:planks")?,
            post: id("base:stone")?,
            water: id("base:water")?,
            depot: id(DEPOT)?,
            pump: id(PUMP)?,
            locker: id(LOCKER)?,
            lamp: id(LAMP_OFF)?,
            sluice: id(SLUICE)?,
        })
    }

    /// 坐标处地图要放的方块；`None` 表示保留地形原样。
    pub fn at(&self, p: [i32; 3]) -> Option<BlockId> {
        let [x, y, z] = p;
        for (console, id) in [
            (DEPOT_AT, self.depot),
            (LOCKER_AT, self.locker),
            (PUMP_AT, self.pump),
        ] {
            if p == console {
                return Some(id);
            }
        }
        if LAMPS.contains(&p) {
            return Some(self.lamp);
        }
        if LAMPS
            .iter()
            .any(|l| l[0] == x && l[2] == z && y > GROUND && y < l[1])
        {
            return Some(self.post);
        }
        // 检修道与水闸要在隔墙和路面之前判断。
        if passage().iter().any(|c| c.0 == p) {
            return Some(if y == GROUND { self.water } else { self.sluice });
        }
        if x == WALL_X && z.abs() <= WALL_HALF && y > GROUND && y <= GROUND + 3 {
            return Some(self.wall);
        }
        for (x0, x1) in [(-5, 1), (6, 12), (30, 36)] {
            if let Some(id) = self.hut(x0, x1, p) {
                return Some(id);
            }
        }
        (y == GROUND && (-5..=40).contains(&x) && (-2..=1).contains(&z)).then_some(self.road)
    }

    /// 一间朝南开门的小屋：x 从 `x0` 到 `x1`，z 从 -8 到 -3，墙高三格加顶。
    fn hut(&self, x0: i32, x1: i32, [x, y, z]: [i32; 3]) -> Option<BlockId> {
        if !(x0..=x1).contains(&x) || !(-8..=-3).contains(&z) || !(GROUND..=GROUND + 4).contains(&y)
        {
            return None;
        }
        if y == GROUND {
            return Some(self.road);
        }
        if y == GROUND + 4 {
            return Some(self.roof);
        }
        let mid = (x0 + x1) / 2;
        let door = z == -3 && (x - mid).abs() <= 1 && y <= GROUND + 2;
        let edge = x == x0 || x == x1 || z == -8 || z == -3;
        (edge && !door).then_some(self.wall)
    }
}

/// 生成阶段：接在超平坦地形之后。
pub struct DistrictStage(pub DistrictBlocks);

impl Stage for DistrictStage {
    fn name(&self) -> &'static str {
        "expedition_district"
    }

    fn apply(&self, _: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let size = mw_world::CHUNK_SIZE as i64;
        // 地图的范围；之外的区块直接跳过。
        if ox > 48 || ox + size < -16 || oz > 32 || oz + size < -32 || oy > 80 || oy + size < 56 {
            return;
        }
        for y in oy..oy + size {
            for z in oz..oz + size {
                for x in ox..ox + size {
                    if let Some(id) = self.0.at([x as i32, y as i32, z as i32]) {
                        chunk.set(x, y, z, id);
                    }
                }
            }
        }
    }
}
