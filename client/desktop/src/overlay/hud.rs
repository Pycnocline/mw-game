//! 常驻 HUD：状态条、F3 调试信息、提示，以及小地图下的坐标。

use super::Overlay;
use egui::{Align2, Color32, FontId, LayerId, Order, Painter, Pos2, Rect};
use glam::Vec3;
use mw_hudlayout::{Layer, Shift, Stage};
use mw_ui::i18n::{tr, tr_args};

/// 画 HUD 需要的游戏状态，每帧由窗口循环填好。
pub struct HudInfo<'a> {
    pub pos: Vec3,
    pub biome: &'a str, // 脚下生态的中文名
    pub yaw: f32,       // 弧度，0 朝北，顺时针
    pub pitch: f32,
    pub creative: bool,
    pub flying: bool,
    pub sprinting: bool,
    pub speed: f32,
    pub speed_scale: f32,
    pub cruise: Option<(f32, bool, Option<mw_player::CruiseLimit>)>, // 飞行速度、自动、限速原因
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
    /// 左上角的帧率文字（不显示时为空）和平滑后的帧率；F3 调试面板开着时不重复画。
    /// 快捷栏在屏幕上的矩形（界面点数，含缩放）；生命、饱腹、氧气条据此摆放。
    pub hotbar: Option<Rect>,
    /// 界面缩放。
    pub gui_scale: f32,
    pub fps_line: Option<String>,
    pub fps: f32,
    /// 随输入设备（键鼠 / 手柄）切换的 HUD 底部按键提示。
    pub prompt_hint: Option<String>,
    pub dash: Vec<String>, // 坐在载具上时的仪表盘
    /// F3 面板里追加的世界信息行（准星方块、光照、视角），精简模式下不画。
    pub extra: Vec<String>,
}

/// 八方位名称。
pub fn facing(yaw: f32) -> String {
    const KEYS: [&str; 8] = [
        "desk.hud.dir.n",
        "desk.hud.dir.ne",
        "desk.hud.dir.e",
        "desk.hud.dir.se",
        "desk.hud.dir.s",
        "desk.hud.dir.sw",
        "desk.hud.dir.w",
        "desk.hud.dir.nw",
    ];
    let deg = yaw.to_degrees().rem_euclid(360.);
    tr(KEYS[((deg + 22.5) / 45.) as usize % 8])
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
        let screen = ctx.content_rect();
        if self.map.open {
            self.draw_full_map(ctx, &p, info);
            return;
        }
        let hotbar = info.hotbar.unwrap_or_else(|| default_hotbar(screen));
        let mut stage = super::stage::hud_stage(screen, hotbar, info);
        if self.shown {
            let mut y = 12.;
            if self.minimap {
                y = self.draw_minimap(ctx, &p, info, &mut stage);
                let right = Pos2::new(screen.right() - 12., y);
                let (v, name) = (info.pos, info.biome);
                let at = format!("{:.0}  {:.0}  {:.0}\n{name}", v.x, v.y, v.z);
                let r = label(&p, right, Align2::RIGHT_TOP, &at, 15., Color32::WHITE);
                stage.reserve("coords", Layer::Hud, super::stage::to_layout(r));
                y = r.bottom() + 6.;
            }
            let phase = if self.clock.is_day() {
                "desk.hud.day"
            } else {
                "desk.hud.night"
            };
            let clock = format!("{} {}", self.clock.text(), tr(phase));
            let clock = if self.clock.frozen() {
                tr_args("desk.hud.clock_frozen", &[("clock", &clock)])
            } else {
                clock
            };
            let r = label(
                &p,
                Pos2::new(screen.right() - 12., y),
                Align2::RIGHT_TOP,
                &clock,
                14.,
                Color32::from_gray(225),
            );
            stage.reserve("clock", Layer::Hud, super::stage::to_layout(r));
            self.draw_net_badge(&p, screen, r.bottom() + 6.);
            self.draw_goal(&p, info);
            self.draw_status(&p, &mut stage, info);
            self.draw_speed_dial(&p);
            if let Some(hint) = info.prompt_hint.as_deref() {
                let at = Pos2::new(screen.right() - 12., screen.bottom() - 12.);
                let (at, anchor) = super::stage::placed(
                    &p,
                    &mut stage,
                    "prompt_hint",
                    Layer::Info,
                    at,
                    Align2::RIGHT_BOTTOM,
                    hint,
                    13.,
                );
                label(&p, at, anchor, hint, 13., Color32::from_gray(225));
            }
            if let Some(v) = info.vitals.as_ref().filter(|v| !v.dead) {
                self.draw_vitals(&p, hotbar, info.gui_scale.max(0.5), v, info.hunger.as_ref());
            }
            if self.debug {
                self.draw_debug(&p, &mut stage, info);
            } else if let Some(text) = &info.fps_line {
                let at = Pos2::new(12., 12.);
                label(&p, at, Align2::LEFT_TOP, text, 15., Color32::WHITE);
            }
            self.draw_tools(&p, screen);
            if let Some(n) = info.notice {
                let at = Pos2::new(screen.center().x, screen.bottom() - 100.);
                let color = Color32::from_rgb(255, 232, 160);
                let (at, anchor) = super::stage::placed(
                    &p,
                    &mut stage,
                    "notice",
                    Layer::Toast,
                    at,
                    Align2::CENTER_BOTTOM,
                    n,
                    17.,
                );
                label(&p, at, anchor, n, 17., color);
            }
        }
        if info.vitals.is_some_and(|v| v.dead) {
            self.draw_death(&p, screen);
        }
        self.draw_chat(&p, &mut stage);
        self.draw_net_overlays(ctx, &p, screen);
    }

    fn draw_debug(&self, p: &Painter, stage: &mut Stage, info: &HudInfo) {
        let (cx, cz) = (
            (info.pos.x / 16.).floor() as i32,
            (info.pos.z / 16.).floor() as i32,
        );
        let brief = [
            format!("mw-game {}", info.build),
            format!("{:.0} FPS", info.fps),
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
            format!("{:.0} FPS", info.fps),
            tr_args(
                "desk.hud.dbg_frame",
                &[
                    ("ms", &format!("{:.2}", info.frame_ms)),
                    (
                        "gpu",
                        &info.gpu_ms.map_or("—".into(), |m| format!("{m:.2} ms")),
                    ),
                    (
                        "present",
                        if info.present.is_empty() {
                            "—"
                        } else {
                            info.present
                        },
                    ),
                ],
            ),
            format!(
                "XYZ  {:.2}  {:.2}  {:.2}",
                info.pos.x, info.pos.y, info.pos.z
            ),
            tr_args(
                "desk.hud.dbg_block",
                &[
                    ("x", &info.pos.x.floor().to_string()),
                    ("y", &info.pos.y.floor().to_string()),
                    ("z", &info.pos.z.floor().to_string()),
                    ("cx", &cx.to_string()),
                    ("cz", &cz.to_string()),
                ],
            ),
            tr_args(
                "desk.hud.dbg_facing",
                &[
                    ("dir", &facing(info.yaw)),
                    (
                        "yaw",
                        &format!("{:.0}", info.yaw.to_degrees().rem_euclid(360.)),
                    ),
                    ("pitch", &format!("{:.0}", -info.pitch.to_degrees())),
                ],
            ),
            tr_args(
                "desk.hud.dbg_speed",
                &[("speed", &format!("{:.1}", info.speed))],
            ),
            tr_args(
                "desk.hud.dbg_chunks",
                &[
                    ("loaded", &info.loaded.to_string()),
                    ("meshes", &info.meshes.to_string()),
                ],
            ),
            tr_args(
                "desk.hud.dbg_explored",
                &[("n", &self.cache.len().to_string())],
            ),
        ];
        if !self.debug_brief {
            lines.extend(full);
            lines.extend(info.extra.iter().cloned());
        }
        let mut y = 12.;
        for l in lines {
            // 窗口窄时右上角的小地图会盖住长行，往下让开。
            let (at, anchor) = super::stage::placed_dir(
                p,
                stage,
                ("debug", Layer::Info, Shift::Down),
                (Pos2::new(12., y), Align2::LEFT_TOP),
                &l,
                14.,
            );
            let r = label(p, at, anchor, &l, 14., Color32::WHITE);
            y = r.bottom() + 5.;
        }
    }
}

/// 没有给出快捷栏矩形时，按未缩放的默认尺寸估一个。
fn default_hotbar(screen: Rect) -> Rect {
    let h = mw_ui::hud::HOTBAR_SLOT;
    let w = 9. * h;
    Rect::from_min_size(
        Pos2::new(screen.center().x - w / 2., screen.bottom() - h - 8.),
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
