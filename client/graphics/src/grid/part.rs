//! 不是整格的灯在网格里的样子：几个小盒子，亮的灯芯和暗的底座分开。

/// 一盏灯最多记几个盒子。
pub const LAMP_PARTS: usize = 2;

/// 倒影里的一盏灯。没有盒子时看不见。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LampLook {
    pub parts: [Option<LampPart>; LAMP_PARTS],
    /// 发光部分看上去的颜色（显示编码）。和照出去的光不一定同色。
    pub color: [u8; 3],
}

impl LampLook {
    /// 两个盒子，然后是颜色。
    pub(super) fn packed(self) -> [u32; 3] {
        let [a, b] = self.parts.map(|p| p.map_or(0, LampPart::packed));
        let [red, green, blue] = self.color;
        [a, b, u32::from_le_bytes([red, green, blue, 0])]
    }
}

/// 灯的一个盒子，坐标单位是 1/32 格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LampPart {
    /// 三个方向的下界，0 到 31。
    pub min: [u8; 3],
    /// 三个方向的上界，1 到 32，都大于下界。
    pub max: [u8; 3],
    /// 会不会发光。不发光的按深灰色画。
    pub glow: bool,
}

impl LampPart {
    /// 0–14 位下界，15–29 位上界减一，每个数五位；30 位发光，31 位表示有这个盒子。
    fn packed(self) -> u32 {
        let five = |v: [u8; 3]| (0..3).fold(0, |all, i| all | u32::from(v[i].min(31)) << (5 * i));
        let high = self.max.map(|v| v.saturating_sub(1));
        five(self.min) | five(high) << 15 | u32::from(self.glow) << 30 | 1 << 31
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_cell_fits_in_the_bits() {
        let part = |glow| LampPart {
            min: [0, 1, 2],
            max: [32, 31, 3],
            glow,
        };
        let bits = 1 << 5 | 2 << 10 | 31 << 15 | 30 << 20 | 2 << 25 | 1 << 31;
        assert_eq!(part(false).packed(), bits);
        assert_eq!(part(true).packed(), bits | 1 << 30);
    }
}
