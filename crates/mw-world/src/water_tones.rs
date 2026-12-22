//! 区块的按列水色下标：一列两位，只影响画面，不参与模拟。

use crate::CHUNK_SIZE;

const SIDE: usize = CHUNK_SIZE as usize;

/// 一个区块 16×16 列的水色下标，按 `z * 16 + x` 排，每字节四列、低位在前。
pub type WaterTones = [u8; SIDE * SIDE / 4];

/// 读出区块内某一列的下标；坐标越界时取最近的边列。
pub fn water_tone_at(tones: &WaterTones, x: i32, z: i32) -> u8 {
    let i = z.clamp(0, CHUNK_SIZE - 1) as usize * SIDE + x.clamp(0, CHUNK_SIZE - 1) as usize;
    (tones[i / 4] >> (i % 4 * 2)) & 3
}

/// 写入一列的下标（只取低两位），该列须尚未写过。
pub fn set_water_tone(tones: &mut WaterTones, x: usize, z: usize, tone: u8) {
    let i = z * SIDE + x;
    tones[i / 4] |= (tone & 3) << (i % 4 * 2);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_round_trip() {
        let mut tones: WaterTones = [0; 64];
        set_water_tone(&mut tones, 5, 9, 3);
        set_water_tone(&mut tones, 6, 9, 1);
        assert_eq!(water_tone_at(&tones, 5, 9), 3);
        assert_eq!(water_tone_at(&tones, 6, 9), 1);
        assert_eq!(water_tone_at(&tones, 7, 9), 0);
        assert_eq!(water_tone_at(&tones, 99, -1), water_tone_at(&tones, 15, 0));
    }
}
