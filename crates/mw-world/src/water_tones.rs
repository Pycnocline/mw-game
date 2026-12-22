//! 区块的按列气候标记：一列半个字节，低两位是水色下标，高两位是降水种类。
//! 单机按种子现算，联机由服务端随整帧区块发（客户端拿不到种子）。

use crate::{Precipitation, CHUNK_SIZE};

const SIDE: usize = CHUNK_SIZE as usize;

/// 一个区块 16×16 列的气候标记，按 `z * 16 + x` 排，每字节两列、低位在前。
pub type WaterTones = [u8; SIDE * SIDE / 2];

fn nibble(tones: &WaterTones, x: i32, z: i32) -> u8 {
    let i = z.clamp(0, CHUNK_SIZE - 1) as usize * SIDE + x.clamp(0, CHUNK_SIZE - 1) as usize;
    (tones[i / 2] >> (i % 2 * 4)) & 15
}

/// 读出区块内某一列的水色下标；坐标越界时取最近的边列。
pub fn water_tone_at(tones: &WaterTones, x: i32, z: i32) -> u8 {
    nibble(tones, x, z) & 3
}

/// 读出区块内某一列的地区降水种类（不含高山降雪）；越界同上。
pub fn column_precipitation(tones: &WaterTones, x: i32, z: i32) -> Precipitation {
    match nibble(tones, x, z) >> 2 {
        1 => Precipitation::Snow,
        2 => Precipitation::None,
        _ => Precipitation::Rain,
    }
}

/// 写入一列的水色下标（只取低两位）和降水种类，该列须尚未写过。
pub fn set_column_climate(
    tones: &mut WaterTones,
    x: usize,
    z: usize,
    tone: u8,
    precipitation: Precipitation,
) {
    let i = z * SIDE + x;
    let kind = match precipitation {
        Precipitation::Rain => 0,
        Precipitation::Snow => 1,
        Precipitation::None => 2,
    };
    tones[i / 2] |= ((tone & 3) | (kind << 2)) << (i % 2 * 4);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_round_trip() {
        let mut tones: WaterTones = [0; 128];
        set_column_climate(&mut tones, 5, 9, 3, Precipitation::Snow);
        set_column_climate(&mut tones, 6, 9, 1, Precipitation::None);
        assert_eq!(water_tone_at(&tones, 5, 9), 3);
        assert_eq!(water_tone_at(&tones, 6, 9), 1);
        assert_eq!(water_tone_at(&tones, 7, 9), 0);
        assert_eq!(column_precipitation(&tones, 5, 9), Precipitation::Snow);
        assert_eq!(column_precipitation(&tones, 6, 9), Precipitation::None);
        assert_eq!(column_precipitation(&tones, 7, 9), Precipitation::Rain);
        assert_eq!(water_tone_at(&tones, 99, -1), water_tone_at(&tones, 15, 0));
    }
}
