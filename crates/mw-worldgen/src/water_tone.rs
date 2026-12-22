//! 生态到水色下标的对应，以及按区块算出整张水色表（单机客户端和权威端共用）。

use crate::climate::{Biome, ClimateSource, LatticeClimate};
use mw_world::{set_water_tone, ChunkPos, WaterTones, CHUNK_SIZE};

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

/// 一个区块的水色表；整块都是原色时返回 `None`。
pub fn chunk_water_tones(seed: i64, chunk: ChunkPos) -> Option<WaterTones> {
    let climate = LatticeClimate::default();
    let origin = chunk.origin();
    let mut tones: WaterTones = [0; 64];
    for z in 0..CHUNK_SIZE {
        for x in 0..CHUNK_SIZE {
            let (wx, wz) = (i64::from(origin.x + x), i64::from(origin.z + z));
            let tone = water_tone(climate.biome(seed, wx, wz));
            set_water_tone(&mut tones, x as usize, z as usize, tone);
        }
    }
    (tones != [0; 64]).then_some(tones)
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
