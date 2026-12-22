//! 一种要测的配置：尺寸、档位、渲染比例和单项开关，以及怎么把它装到渲染器上。

use crate::voxel_view as view;
use mw_graphics::voxel::{effects::Effects, pack::Tier};
use mw_graphics::{Quality, Renderer, UpscaleMethod};

/// 关掉一项再测，和全开相减就是这一项的开销。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Toggle {
    Shadow,
    Clouds,
    Shafts,
    Glow,
    Leaves,
    Msaa,
}

impl Toggle {
    pub const ALL: [Self; 6] = [
        Self::Shadow,
        Self::Clouds,
        Self::Shafts,
        Self::Glow,
        Self::Leaves,
        Self::Msaa,
    ];

    /// 报告里的名字和说明。
    pub fn names(self) -> (&'static str, &'static str) {
        match self {
            Self::Shadow => ("no_shadow", "关阴影"),
            Self::Clouds => ("no_clouds", "关云"),
            Self::Shafts => ("no_shafts", "关光柱"),
            Self::Glow => ("no_glow", "关光晕与自动曝光"),
            Self::Leaves => ("no_leaves", "关树叶透光"),
            Self::Msaa => ("no_msaa", "关多重采样"),
        }
    }

    /// 这一档有没有这项效果；没有就不必测。
    pub fn applies(self, tier: Tier, glow: bool) -> bool {
        match self {
            // 最高档固定单采样。
            Self::Msaa => tier != Tier::Top,
            Self::Glow => matches!(tier, Tier::High | Tier::Top) && glow,
            Self::Shafts => matches!(tier, Tier::High | Tier::Top),
            Self::Shadow | Self::Clouds | Self::Leaves => tier != Tier::Baseline,
        }
    }

    fn effects(self) -> Effects {
        let without = |e| Effects::ALL.without(e);
        match self {
            Self::Shadow => without(Effects::SHADOW),
            Self::Clouds => without(Effects::CLOUDS),
            Self::Shafts => without(Effects::SHAFTS),
            Self::Glow => without(Effects::BLOOM).without(Effects::EXPOSURE),
            Self::Leaves => without(Effects::LEAVES),
            Self::Msaa => Effects::ALL,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Case {
    pub size: [u32; 2],
    pub tier: Tier,
    /// 渲染比例；小于 1 时用时域超分放大。
    pub scale: f32,
    pub glow: bool,
    pub off: Option<Toggle>,
    /// 缩小渲染时用自研超分；否则用通用超分。
    pub own: bool,
}

impl Case {
    pub fn new(size: [u32; 2], tier: Tier, scale: f32, glow: bool) -> Self {
        Self {
            size,
            tier,
            scale,
            glow,
            off: None,
            own: false,
        }
    }

    pub fn own_upscale(&self) -> Self {
        Self {
            own: true,
            ..self.clone()
        }
    }

    pub fn with(&self, off: Toggle) -> Self {
        Self {
            off: Some(off),
            ..self.clone()
        }
    }

    /// 全开的那份配置。
    pub fn base(&self) -> Self {
        Self {
            off: None,
            ..self.clone()
        }
    }

    /// 稳定的名字，两份报告按它配对。
    pub fn key(&self) -> String {
        let tier = match self.tier {
            Tier::Low => "low",
            Tier::Baseline => "standard",
            Tier::High => "high",
            Tier::Top => "top",
        };
        let mut key = format!("{}x{}/{tier}", self.size[0], self.size[1]);
        if self.glow {
            key += "+glow";
        }
        if self.scale < 1. {
            key += &format!("/{:.0}%", self.scale * 100.);
        }
        if self.own {
            key += "/own";
        }
        if let Some(off) = self.off {
            key += "/";
            key += off.names().0;
        }
        key
    }

    /// 实际绘制的像素数。
    pub fn pixels(&self) -> f64 {
        self.size
            .iter()
            .map(|v| (f64::from(*v) * f64::from(self.scale)).round())
            .product()
    }

    /// 从 `now` 切到这份配置，只改不同的部分。返回渲染器用不了时的说明。
    pub fn apply(&self, gpu: &mut Renderer, now: Option<&Case>) -> Result<(), String> {
        let msaa = |c: &Case| c.off != Some(Toggle::Msaa);
        if now.is_none_or(|n| n.tier != self.tier) {
            view::set_shaders(gpu, self.tier)?;
        }
        if now.is_none_or(|n| n.glow != self.glow) {
            gpu.set_glow(self.glow)?;
        }
        if now.is_none_or(|n| msaa(n) != msaa(self)) {
            gpu.set_multisample(msaa(self))?;
        }
        if now.is_none_or(|n| n.size != self.size) {
            gpu.resize(self.size);
            gpu.keep_offscreen_target();
        }
        gpu.set_quality(Quality {
            scale: self.scale,
            temporal: self.scale < 1.,
            method: if self.own {
                UpscaleMethod::Own
            } else {
                UpscaleMethod::General
            },
            ..Quality::default()
        });
        if let Some((voxels, _)) = gpu.voxels() {
            voxels.effects = self.off.map_or(Effects::ALL, Toggle::effects);
        }
        Ok(())
    }
}
