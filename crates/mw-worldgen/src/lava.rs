//! 熔岩：深层洞穴里的熔岩湖，以及水遇熔岩生成的两种岩石。
//!
//! 熔岩源 `base:lava` 和流动方块 `base:lava_flow1` 到 `flow7` 按流体规则流动（见 `mw_world::fluid_sim`）：
//! 蔓延 3 格，每 30 个游戏刻一步（比水慢六倍），不会自己长出新源。
//! 水碰到熔岩源，源变成火山玻璃；水碰到流动的熔岩，流动变成冷却玄武岩。

use crate::access::{ChunkAccess, SIZE};
use crate::generator::{GenCtx, Stage};
use crate::palette::{solid, Adder, BlockId, FluidParams};
use mw_world::{BlockRegistry, Registry, AIR};

const LAVA: FluidParams = FluidParams {
    name: "base:lava",
    class: mw_world::FluidClass::Lava,
    max_flow: 3,
    tick_interval: 30,
    infinite: false,
    translucent: false,
    emission: 15,
};

/// 熔岩湖的液面：这个高度以下的洞穴空气都被熔岩占据。
pub const LAKE_TOP: i64 = 14;

#[derive(Clone, Debug)]
pub struct Lava {
    pub source: BlockId,
    /// 水遇熔岩源生成的硬岩。
    pub glass: BlockId,
    /// 水遇流动熔岩生成的碎石类。
    pub basalt: BlockId,
}

impl Default for Lava {
    /// 登记前三项都以空气占位，登记调色板后才有实际编号。
    fn default() -> Self {
        Lava {
            source: AIR,
            glass: AIR,
            basalt: AIR,
        }
    }
}

impl Lava {
    pub(crate) fn register(
        reg: &mut Registry,
        adder: &mut Adder,
        water: BlockId,
    ) -> Result<Lava, String> {
        let (kind, source) = adder.fluid(reg, LAVA)?;
        let glass = adder.add(reg, "volcanic_glass", solid(5000))?;
        let basalt = adder.add(reg, "cooled_basalt", solid(1800))?;
        let water_kind = reg.fluid(water).ok_or("水不是流体")?.kind;
        reg.set_fluid_contact(kind, water_kind, glass, basalt)?;
        Ok(Lava {
            source,
            glass,
            basalt,
        })
    }
}

/// 洞穴最深处的熔岩湖：`LAKE_TOP` 以下的洞穴空气换成熔岩源。放在洞穴之后。
pub struct LavaStage;

impl Stage for LavaStage {
    fn name(&self) -> &'static str {
        "lava"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let top = (oy + SIZE - 1).min(LAKE_TOP);
        for y in oy.max(1)..=top {
            for z in oz..oz + SIZE {
                for x in ox..ox + SIZE {
                    if chunk.get(x, y, z) == Some(AIR) {
                        chunk.set(x, y, z, ctx.palette.lava.source);
                    }
                }
            }
        }
    }
}
