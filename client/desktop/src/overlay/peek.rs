//! F3+V、F3+C 换着看渲染的中间画面，F3+O 看重复绘制图。画面由渲染器给，这里只管选和说明。

use super::hud::label;
use super::Overlay;
use egui::{Align2, Color32, Painter, Pos2, Rect, Vec2};
use mw_graphics::peek::{Peek, HEAT};
use mw_graphics::Renderer;
use mw_ui::i18n::{tr, tr_args};

/// 选了哪张。换画质后那张可能没有，那时照平常显示并说明。
#[derive(Default)]
pub struct Peeker {
    steps: i32,
    overdraw: bool,
    what: Option<Peek>,
    /// 第几张、共几张；这一档没有选中的那张时为 `None`。
    place: Option<(usize, usize)>,
}

impl Peeker {
    /// 往后或往前换一张，走到头就关掉。
    pub fn step(&mut self, by: i32) {
        self.steps += by;
    }

    /// 开关重复绘制图；正在看别的就换过去。
    pub fn overdraw(&mut self) {
        self.overdraw = !self.overdraw;
    }

    /// 每次画之前调用。没在看也没按键时只确认渲染器也关着。
    pub fn apply(&mut self, gpu: &mut Renderer) {
        let steps = std::mem::take(&mut self.steps);
        let overdraw = std::mem::take(&mut self.overdraw);
        if steps == 0 && !overdraw && self.what.is_none() {
            gpu.set_peek(None);
            return;
        }
        let all = gpu.peeks();
        if overdraw {
            self.what = Some(Peek::Overdraw).filter(|w| self.what != Some(*w));
        }
        self.what = moved(&all, self.what, steps);
        let at = |w| all.iter().position(|x| *x == w);
        self.place = self.what.and_then(at).map(|k| (k + 1, all.len()));
        gpu.set_peek(self.what);
    }
}

/// 从 `now` 走 `steps` 张。平常画面算一圈里的第 0 张。
fn moved(all: &[Peek], now: Option<Peek>, steps: i32) -> Option<Peek> {
    if steps == 0 {
        return now;
    }
    let at = now.and_then(|w| all.iter().position(|x| *x == w));
    let k = at.map_or(0, |k| k as i32 + 1) + steps;
    let k = k.rem_euclid(all.len() as i32 + 1);
    (k > 0).then(|| all[k as usize - 1])
}

/// 名字和怎么看。
fn text(what: Peek) -> String {
    tr(match what {
        Peek::Overdraw => "desk.peek.overdraw",
        Peek::ShadowNear => "desk.peek.shadow_near",
        Peek::ShadowFar => "desk.peek.shadow_far",
        Peek::Clouds => "desk.peek.clouds",
        Peek::Mirror => "desk.peek.mirror",
        Peek::Albedo => "desk.peek.albedo",
        Peek::Normal => "desk.peek.normal",
        Peek::Occlusion => "desk.peek.occlusion",
        Peek::SkyLight => "desk.peek.sky_light",
        Peek::BlockLight => "desk.peek.block_light",
        Peek::Glow => "desk.peek.glow",
        Peek::Roughness => "desk.peek.roughness",
        Peek::Metal => "desk.peek.metal",
        Peek::Wetness => "desk.peek.wetness",
        Peek::Indirect => "desk.peek.indirect",
        Peek::Depth => "desk.peek.depth",
        Peek::Scene => "desk.peek.scene",
        Peek::Motion => "desk.peek.motion",
        Peek::Reactive => "desk.peek.reactive",
        Peek::Upscaled => "desk.peek.upscaled",
    })
}

impl Overlay {
    /// 屏幕上方的说明；重复绘制图另画一排色块。
    pub(super) fn draw_peek(&self, p: &Painter, screen: Rect) {
        let Some(what) = self.peek.what else { return };
        let head = match self.peek.place {
            Some((k, n)) => {
                let (k, n) = (k.to_string(), n.to_string());
                let args = [("what", text(what)), ("k", k), ("n", n)];
                tr_args(
                    "desk.peek.head",
                    &args.each_ref().map(|(a, b)| (*a, b.as_str())),
                )
            }
            None => tr("desk.peek.absent"),
        };
        let blue = Color32::from_rgb(150, 210, 255);
        let mut at = Pos2::new(screen.center().x, screen.top() + 14.);
        at.y = label(p, at, Align2::CENTER_TOP, &head, 14., blue).bottom() + 6.;
        at.y = label(p, at, Align2::CENTER_TOP, &tr("desk.peek.keys"), 12., blue).bottom() + 8.;
        if what != Peek::Overdraw || self.peek.place.is_none() {
            return;
        }
        let size = Vec2::new(34., 20.);
        at.x -= size.x * HEAT.len() as f32 * 0.5;
        for (k, [r, g, b]) in HEAT.into_iter().enumerate() {
            let cell = Rect::from_min_size(at, size);
            p.rect_filled(cell, 0., Color32::from_rgb(r, g, b));
            let more = if k + 1 == HEAT.len() { "+" } else { "" };
            let number = format!("{k}{more}");
            label(
                p,
                cell.center(),
                Align2::CENTER_CENTER,
                &number,
                12.,
                Color32::WHITE,
            );
            at.x += size.x;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stepping_goes_round_through_the_ordinary_picture() {
        let all = [Peek::Overdraw, Peek::Depth, Peek::Scene];
        let mut now = None;
        let mut seen = vec![];
        for _ in 0..4 {
            now = moved(&all, now, 1);
            seen.push(now);
        }
        assert_eq!(seen, [Some(all[0]), Some(all[1]), Some(all[2]), None]);
        assert_eq!(moved(&all, None, -1), Some(Peek::Scene));
        assert_eq!(moved(&all, Some(Peek::Depth), 0), Some(Peek::Depth));
        // 换画质后没有这张了，从头数起。
        assert_eq!(moved(&all, Some(Peek::Motion), 1), Some(Peek::Overdraw));
    }
}
