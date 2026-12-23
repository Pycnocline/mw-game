//! 生态到水色下标和降水种类的对应，以及按区块算出整张气候标记表（单机客户端和权威端共用）。

use crate::climate::{Biome, ClimateSource, LatticeClimate};
use mw_world::{coord, set_column_climate, ChunkPos, Precipitation, WaterTones, CHUNK_SIZE};

/// 水色下标：0 原色，1 热带青绿，2 沼泽浑绿，3 寒带深蓝。
pub fn water_tone(biome: Biome) -> u8 {
    use Biome::*;
    match biome {
        Rainforest | LavenderHills | FlowerPlain => 1,
        Wetland | SteamForest => 2,
        Tundra | Taiga | SnowRidge | Redwood => 3,
        _ => 0,
    }
}

/// 生态的降水种类（不含高山降雪）。
pub fn precipitation(biome: Biome) -> Precipitation {
    use Biome::*;
    match biome {
        Tundra | SnowRidge => Precipitation::Snow,
        RedSand | Scrub => Precipitation::None,
        _ => Precipitation::Rain,
    }
}

/// 按种子查某一列的地区降水种类。
pub fn precipitation_at(seed: i64, x: i64, z: i64) -> Precipitation {
    precipitation(LatticeClimate::default().biome(seed, x, z))
}

/// 一个区块的气候标记表；整块都是原色且下雨时返回 `None`。
pub fn chunk_water_tones(seed: i64, chunk: ChunkPos) -> Option<WaterTones> {
    let climate = LatticeClimate::default();
    let origin = chunk.origin();
    let mut tones: WaterTones = [0; 128];
    for z in 0..CHUNK_SIZE {
        for x in 0..CHUNK_SIZE {
            let (wx, wz) = (
                i64::from(origin.x + coord(x)),
                i64::from(origin.z + coord(z)),
            );
            let biome = climate.biome(seed, wx, wz);
            let (tone, kind) = (water_tone(biome), precipitation(biome));
            set_column_climate(&mut tones, x as usize, z as usize, tone, kind);
        }
    }
    (tones != [0; 128]).then_some(tones)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tones_fit_two_bits() {
        assert!(Biome::ALL.iter().all(|&b| water_tone(b) < 4));
        assert_eq!(water_tone(Biome::Meadow), 0);
    }
}
