//! 低档和高档光影的效果开关：每项效果一位，经 `Globals.fog.w` 传给着色器。
//! 着色器一侧的同名常量在 `shaders/frame.wgsl`。

/// 要开的效果。用于逐项量开销，和以后在设置里单独关闭。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Effects(u32);

impl Effects {
    /// 晨昏的晚霞。
    pub const SKY: Self = Self(1);
    /// 云。
    pub const CLOUDS: Self = Self(2);
    /// 近处的太阳阴影。
    pub const SHADOW: Self = Self(4);
    /// 灯火的暖色光和发光方块的亮度。
    pub const LAMP: Self = Self(8);
    /// 水面反射天空。
    pub const WATER: Self = Self(16);
    /// 树叶和草透光。
    pub const LEAVES: Self = Self(32);
    /// 空气里的光柱，只有高档有。
    pub const SHAFTS: Self = Self(64);
    /// 亮处向外的光晕，只有高档有。
    pub const BLOOM: Self = Self(128);
    /// 按画面亮度慢慢调整的曝光，只有高档有。
    pub const EXPOSURE: Self = Self(256);
    /// 下雨时的雨丝和水花，各档都有。
    pub const RAIN: Self = Self(512);
    /// 材质图的凹凸，只有最高档有。
    pub const RELIEF: Self = Self(1024);
    /// 全部打开，默认值。
    pub const ALL: Self = Self(2047);

    /// 关掉 `other` 里的效果。
    #[must_use]
    pub fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    pub(crate) fn has(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// 写进全局量的值。单精度浮点能准确表示 24 位以内的整数，开关不能超过 24 项。
    pub(super) fn packed(self) -> f32 {
        debug_assert!(self.0 < 1 << 24);
        self.0 as f32
    }
}

impl Default for Effects {
    fn default() -> Self {
        Self::ALL
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switches_match_the_shader_constants() {
        let source = include_str!("shaders/frame.wgsl");
        for (name, e) in [
            ("SKY", Effects::SKY),
            ("CLOUDS", Effects::CLOUDS),
            ("SHADOW", Effects::SHADOW),
            ("LAMP", Effects::LAMP),
            ("WATER", Effects::WATER),
            ("LEAVES", Effects::LEAVES),
            ("SHAFTS", Effects::SHAFTS),
            ("BLOOM", Effects::BLOOM),
            ("EXPOSURE", Effects::EXPOSURE),
            ("RAIN", Effects::RAIN),
            ("RELIEF", Effects::RELIEF),
        ] {
            let line = format!("const FX_{name} = {}u;", e.0);
            assert!(source.contains(&line), "{line}");
            assert!(Effects::ALL.has(e) && !Effects::ALL.without(e).has(e));
        }
    }
}
