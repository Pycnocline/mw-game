//! 画面检查：把一帧里的某张中间画面铺到窗口上看，或者看每个像素被画了几遍。
//!
//! 只读渲染器已有的贴图，不改画法；没打开时每帧只多一次判断。重复绘制图要把
//! 可见区块另画一遍来数，只在看它的时候才画。
use crate::view::NEAR;
use crate::voxel::overdraw::Counter;
use crate::Renderer;
use wgpu::*;

mod show;

#[cfg(test)]
pub(crate) fn shader_sources() -> Vec<(String, String)> {
    let names = ["peek", "peek 多重采样"];
    names
        .map(str::to_owned)
        .into_iter()
        .zip(show::sources())
        .collect()
}

/// 能看的画面，按一帧里产生的先后排列。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Peek {
    /// 每个像素着色了几遍，颜色见 [`HEAT`]。
    Overdraw,
    ShadowNear,
    ShadowFar,
    Clouds,
    Mirror,
    Albedo,
    Normal,
    Occlusion,
    SkyLight,
    BlockLight,
    Glow,
    Roughness,
    Metal,
    Wetness,
    Indirect,
    Depth,
    /// 后处理之前的场景颜色。
    Scene,
    Motion,
    Reactive,
    /// 放大之后、后处理之前。
    Upscaled,
}

/// 重复绘制图的颜色：没画、1 遍、2 遍……最后一种是 8 遍及以上。
pub const HEAT: [[u8; 3]; 9] = [
    [10, 10, 14],
    [30, 60, 150],
    [30, 130, 190],
    [40, 170, 110],
    [170, 200, 50],
    [245, 190, 40],
    [240, 120, 30],
    [220, 40, 40],
    [255, 235, 235],
];

/// 数值怎么换算成颜色。
#[derive(Clone, Copy, Debug)]
pub(crate) enum Show {
    /// 显示空间的颜色。
    Colour,
    /// 线性亮度，按平均亮度自动曝光。
    Light,
    /// 透视深度，近亮远暗。
    Depth,
    /// 折成正方形的法线。
    Normal,
    Motion,
    /// 单独一个通道，0 到 1。
    Channel(u32),
    Count,
    /// 正交深度，按图里最近到最远拉开。
    Shadow,
}

impl Show {
    /// 着色器里的 `KIND_*` 和通道。
    fn code(self) -> (u32, u32) {
        match self {
            Self::Colour => (0, 0),
            Self::Light => (1, 0),
            Self::Depth => (2, 0),
            Self::Normal => (3, 0),
            Self::Motion => (4, 0),
            Self::Channel(k) => (5, k),
            Self::Count => (6, 0),
            Self::Shadow => (7, 0),
        }
    }
}

/// 一张能看的画面和它的看法。
pub(crate) type Source<'a> = (Peek, &'a TextureView, Show);

/// 正在看哪张，以及看它要的东西；不看时全部放掉。
#[derive(Default)]
pub(crate) struct Peeking {
    what: Option<Peek>,
    screen: Option<show::Screen>,
    counter: Option<Counter>,
}

impl Peeking {
    /// 要读场景深度，主通道得把它写回显存。
    pub fn on(&self) -> bool {
        self.what.is_some()
    }
}

impl Renderer {
    /// 看哪张中间画面，`None` 恢复平常画面。这一档没有的画面照平常显示。
    pub fn set_peek(&mut self, what: Option<Peek>) {
        if self.peek.what == what {
            return;
        }
        self.peek.what = what;
        if what != Some(Peek::Overdraw) {
            self.peek.counter = None;
        }
        if what.is_none() {
            self.peek.screen = None;
        }
    }

    pub fn peek(&self) -> Option<Peek> {
        self.peek.what
    }

    /// 现在这一档画质下有哪些能看。
    pub fn peeks(&self) -> Vec<Peek> {
        let count = self.voxel.as_ref().filter(|v| v.can_count());
        let count = count.map(|_| Peek::Overdraw);
        let rest = self.peek_sources().into_iter().map(|(what, ..)| what);
        count.into_iter().chain(rest).collect()
    }

    fn peek_sources(&self) -> Vec<Source<'_>> {
        let t = &self.stage.targets;
        let mut all = self.voxel.as_ref().map_or(Vec::new(), |v| v.peeks());
        if let Some(view) = self.effects.iter().find_map(|(_, e)| e.indirect()) {
            all.push((Peek::Indirect, view, Show::Light));
        }
        all.push((Peek::Depth, &t.depth.view, Show::Depth));
        let colour = if self.stage.linear() {
            Show::Light
        } else {
            Show::Colour
        };
        if let Some(scene) = &t.scene {
            all.push((Peek::Scene, &scene.view, colour));
        }
        if let Some(images) = &t.temporal {
            all.push((Peek::Motion, &images.motion.view, Show::Motion));
            all.push((Peek::Reactive, &images.reactive.view, Show::Channel(0)));
            all.push((Peek::Upscaled, &images.result.view, colour));
        }
        all
    }

    /// 正在看中间画面时，用它盖掉画好的场景。界面随后照常叠加。
    pub(crate) fn draw_peek(
        &mut self,
        encoder: &mut CommandEncoder,
        target: &TextureView,
        far: f32,
    ) {
        let Some(what) = self.peek.what else { return };
        let s = &self.screen;
        let mut peek = std::mem::take(&mut self.peek);
        let screen = peek
            .screen
            .get_or_insert_with(|| show::Screen::new(&s.device, s.format));
        let found = if what == Peek::Overdraw {
            let size = self.stage.targets.render;
            let voxels = self.voxel.as_ref().filter(|v| v.has_chunks());
            voxels.and_then(|v| v.count(&s.device, encoder, size, &mut peek.counter))
        } else {
            let mut all = self.peek_sources().into_iter();
            all.find(|(w, ..)| *w == what)
                .map(|(_, view, show)| (view, show))
        };
        if let Some(source) = found {
            let window = show::Window {
                size: s.size,
                near: NEAR,
                far,
            };
            screen.draw((&s.device, &s.queue), encoder, source, &window, target);
            if let Some(t) = &s.timer {
                t.mark(encoder, "peek");
            }
        }
        self.peek = peek;
    }
}
