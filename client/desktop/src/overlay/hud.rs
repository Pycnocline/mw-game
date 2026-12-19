//! 常驻 HUD：状态条、F3 调试信息、提示，以及小地图下的坐标。

use super::Overlay;
use egui::{Align2, Color32, FontId, LayerId, Order, Painter, Pos2, Rect};
use glam::Vec3;

/// 画 HUD 需要的游戏状态，每帧由窗口循环填好。
pub struct HudInfo<'a> {
    pub pos: Vec3,
    /// 弧度，0 朝北，顺时针。
    pub yaw: f32,
    pub pitch: f32,
    pub creative: bool,
    pub flying: bool,
    pub sprinting: bool,
    pub speed: f32,
    pub speed_scale: f32,
    pub loaded: usize,
    pub meshes: usize,
    pub notice: Option<&'a str>,
    pub build: &'a str,
    /// 呈现模式名，如 Immediate、Fifo；离屏渲染为空。
    pub present: &'a str,
    /// 主线程每帧耗时和显卡每帧耗时，毫秒。
    pub frame_ms: f32,
    pub gpu_ms: Option<f32>,
    /// 生存模式的生命与氧气；创造模式为空，不画条。
    pub vitals: Option<mw_play::VitalsView>,
    /// 饱腹条；创造模式和轻松强度（没有饱腹条）为空。
    pub hunger: Option<mw_play::HungerView>,
    /// 设置里的“显示帧率”和平滑后的帧率；F3 调试面板开着时不重复画。
    /// 快捷栏在屏幕上的矩形（界面点数，含缩放）；生命、饱腹、氧气条据此摆放。
    pub hotbar: Option<Rect>,
    /// 界面缩放。
    pub gui_scale: f32,
    pub show_fps: bool,
    pub fps: f32,
    /// F3 面板里追加的世界信息行（准星方块、光照、视角），精简模式下不画。
    pub extra: Vec<String>,
}

/// 八方位名称。
pub fn facing(yaw: f32) -> &'static str {
    const NAMES: [&str; 8] = ["北", "东北", "东", "东南", "南", "西南", "西", "西北"];
    let deg = yaw.to_degrees().rem_euclid(360.);
    NAMES[((deg + 22.5) / 45.) as usize % 8]
}

pub(super) fn label(
    p: &Painter,
    at: Pos2,
    anchor: Align2,
    text: &str,
    size: f32,
    color: Color32,
) -> Rect {
    let galley = p.layout_no_wrap(text.to_string(), FontId::proportional(size), color);
    let rect = anchor.anchor_size(at, galley.size());
    p.rect_filled(
        rect.expand2(egui::vec2(5., 2.)),
        3.,
        Color32::from_black_alpha(130),
    );
    p.galley(rect.min, galley, color);
    rect
}

impl Overlay {
    pub fn draw(&self, ctx: &egui::Context, info: &HudInfo) {
        let p = ctx.layer_painter(LayerId::new(Order::Foreground, "mw-hud".into()));
        let screen = ctx.screen_rect();
        if self.map.open {
            self.draw_full_map(ctx, &p, info);
            return;
        }
        if self.shown {
            let mut y = 12.;
            if self.minimap {
                y = self.draw_minimap(ctx, &p, info);
                let right = Pos2::new(screen.right() - 12., y);
                let at = format!("{:.0}  {:.0}  {:.0}", info.pos.x, info.pos.y, info.pos.z);
                let r = label(&p, right, Align2::RIGHT_TOP, &at, 15., Color32::WHITE);
                y = r.bottom() + 6.;
            }
            let clock = format!(
                "{} {}",
                self.clock.text(),
                if self.clock.is_day() {
                    "白天"
                } else {
                    "夜晚"
                }
            );
            let clock = if self.clock.frozen() {
                format!("{clock}（已停止）")
            } else {
                clock
            };
            label(
                &p,
                Pos2::new(screen.right() - 12., y),
                Align2::RIGHT_TOP,
                &clock,
                14.,
                Color32::from_gray(225),
            );
            self.draw_status(&p, screen, info);
            if let Some(v) = info.vitals.as_ref().filter(|v| !v.dead) {
                let hotbar = info.hotbar.unwrap_or_else(|| default_hotbar(screen));
                self.draw_vitals(&p, hotbar, info.gui_scale.max(0.5), v, info.hunger.as_ref());
            }
            if self.debug {
                self.draw_debug(&p, info);
            } else if info.show_fps {
                let text = format!("{:.0} FPS", info.fps);
                let at = Pos2::new(12., 12.);
                label(&p, at, Align2::LEFT_TOP, &text, 15., Color32::WHITE);
            }
            if self.probe_panel {
                self.draw_probe(&p, screen);
            }
            if let Some(n) = info.notice {
                let at = Pos2::new(screen.center().x, screen.bottom() - 100.);
                label(
                    &p,
                    at,
                    Align2::CENTER_BOTTOM,
                    n,
                    17.,
                    Color32::from_rgb(255, 232, 160),
                );
            }
        }
        if info.vitals.is_some_and(|v| v.dead) {
            self.draw_death(&p, screen);
        }
        self.draw_chat(&p, screen);
    }

    /// 左下角的状态：模式、飞行、疾跑、速度倍率。
    fn draw_status(&self, p: &Painter, screen: Rect, info: &HudInfo) {
        let mut parts = vec![if info.creative {
            "创造模式"
        } else {
            "生存模式"
        }
        .to_string()];
        if info.flying {
            parts.push("飞行中".into());
        }
        if info.sprinting {
            parts.push("疾跑".into());
        }
        if (info.speed_scale - 1.).abs() > 1e-3 {
            parts.push(format!("速度 ×{}", info.speed_scale));
        }
        let at = Pos2::new(screen.left() + 12., screen.bottom() - 12.);
        let color = if info.flying {
            Color32::from_rgb(150, 220, 255)
        } else {
            Color32::from_gray(225)
        };
        label(p, at, Align2::LEFT_BOTTOM, &parts.join(" · "), 14., color);
    }

    fn draw_debug(&self, p: &Painter, info: &HudInfo) {
        let (cx, cz) = (
            (info.pos.x / 16.).floor() as i32,
            (info.pos.z / 16.).floor() as i32,
        );
        let brief = [
            format!("mw-game {}", info.build),
            format!("{:.0} FPS", self.fps),
            format!(
                "XYZ  {:.2}  {:.2}  {:.2}",
                info.pos.x, info.pos.y, info.pos.z
            ),
        ];
        let mut lines: Vec<String> = if self.debug_brief {
            brief.into()
        } else {
            Vec::new()
        };
        let full = [
            format!("mw-game {}", info.build),
            format!("{:.0} FPS", self.fps),
            format!(
                "帧 {:.2} ms  显卡 {}  呈现 {}",
                info.frame_ms,
                info.gpu_ms.map_or("—".into(), |m| format!("{m:.2} ms")),
                if info.present.is_empty() {
                    "—"
                } else {
                    info.present
                }
            ),
            format!(
                "XYZ  {:.2}  {:.2}  {:.2}",
                info.pos.x, info.pos.y, info.pos.z
            ),
            format!(
                "方块 {} {} {}   区块 {cx} {cz}",
                info.pos.x.floor(),
                info.pos.y.floor(),
                info.pos.z.floor()
            ),
            format!(
                "朝向 {}（{:.0}°）  俯仰 {:.0}°",
                facing(info.yaw),
                info.yaw.to_degrees().rem_euclid(360.),
                -info.pitch.to_degrees()
            ),
            format!("速度 {:.1} 格/秒", info.speed),
            format!("区块 {}  网格 {}", info.loaded, info.meshes),
            format!("地图已探索 {} 列", self.cache.len()),
        ];
        if !self.debug_brief {
            lines.extend(full);
            lines.extend(info.extra.iter().cloned());
        }
        let mut y = 12.;
        for l in lines {
            let r = label(
                p,
                Pos2::new(12., y),
                Align2::LEFT_TOP,
                &l,
                14.,
                Color32::WHITE,
            );
            y = r.bottom() + 5.;
        }
    }
}

/// 没有给出快捷栏矩形时，按未缩放的默认尺寸估一个。
fn default_hotbar(screen: Rect) -> Rect {
    let (w, h) = (9. * 36. + 8. * 3., 36.);
    Rect::from_min_size(
        Pos2::new(screen.center().x - w / 2., screen.bottom() - h - 10.),
        egui::vec2(w, h),
    )
}

#[cfg(test)]
mod tests {
    use super::facing;

    #[test]
    fn eight_directions() {
        assert_eq!(facing(0.), "北");
        assert_eq!(facing(90f32.to_radians()), "东");
        assert_eq!(facing(180f32.to_radians()), "南");
        assert_eq!(facing(-90f32.to_radians()), "西");
        assert_eq!(facing(45f32.to_radians()), "东北");
        assert_eq!(facing(359f32.to_radians()), "北");
    }
}
