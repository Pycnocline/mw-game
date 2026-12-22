use egui::epaint::ClippedShape;
use egui::{pos2, vec2, FontId, Id, LayerId, Order, RawInput, Rect, Shape, Vec2};
use mw_items::{ItemStack, PlayerInv};
use mw_sandbox::builtin;
use mw_ui::{Data, DrawList, Settings, Ui};
use mw_uipaint::{paint, FlatIcons, IconSource, PaintCache};
use std::sync::Arc;

fn layer() -> LayerId {
    LayerId::new(Order::Foreground, Id::new("cache-test"))
}

/// 跑一帧，返回这一帧的图形。`ppp` 是像素密度。
fn frame(ctx: &egui::Context, ppp: f32, draw: impl Fn(&egui::Painter)) -> Vec<ClippedShape> {
    let mut raw = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(900., 600.))),
        ..Default::default()
    };
    raw.viewports
        .entry(raw.viewport_id)
        .or_default()
        .native_pixels_per_point = Some(ppp);
    ctx.run_ui(raw, |ui| draw(&ui.ctx().layer_painter(layer())))
        .shapes
}

/// 背包窗口（图标、文字、边框都有），外加一条宽度可变的横条。
fn commands(bar: f32) -> DrawList {
    let (items, recipes) = builtin().unwrap();
    let data = Data {
        items: &items,
        recipes: &recipes,
    };
    let mut player = PlayerInv::new();
    let gear = items.id("gear").unwrap();
    player.inv.set(0, Some(ItemStack::new(gear, 5)));
    let mut ui = Ui::new((480., 300.), Settings::default());
    ui.open_inventory(false);
    let mut list = DrawList::default();
    ui.draw(&data, &player, None, &mut list);
    list.fill(
        mw_ui::Rect::new(1., 2., bar, 4.),
        mw_ui::draw::Color::rgb(0xff0000),
    );
    list
}

/// 缓存和直接画各用一个上下文。放在一个里，直接画的那帧会让 egui 清掉缓存用的探针文字，
/// 缓存就永远不命中，测了等于没测。
struct Rig {
    cached: egui::Context,
    direct: egui::Context,
    cache: std::cell::RefCell<PaintCache>,
}

impl Rig {
    fn new() -> Self {
        Self {
            cached: egui::Context::default(),
            direct: egui::Context::default(),
            cache: Default::default(),
        }
    }

    /// 用缓存画一帧，核对与直接画的图形相同。
    fn check(&self, bar: f32, scale: f32, origin: Vec2, ppp: f32) -> Vec<ClippedShape> {
        let cached = frame(&self.cached, ppp, |p| {
            let mut list = commands(bar);
            let mut cache = self.cache.borrow_mut();
            cache.paint(p, &mut list, scale, origin, &FlatIcons);
        });
        let direct = frame(&self.direct, ppp, |p| {
            // 缓存多排的那段探针文字也占图集，这边照排一份，字形坐标才可比。
            let _ = p.layout_no_wrap("·".into(), FontId::proportional(10.), egui::Color32::WHITE);
            paint(p, &commands(bar), scale, origin, &FlatIcons)
        });
        assert!(!direct.is_empty());
        assert!(cached == direct, "沿用的图形和直接画的不同");
        cached
    }

    /// 画一帧，返回图标来源是否被重新调用，也就是有没有真的重画。
    fn repainted(&self, bar: f32) -> bool {
        let icons = Counting::default();
        frame(&self.cached, 1., |p| {
            let mut cache = self.cache.borrow_mut();
            cache.paint(p, &mut commands(bar), 1., Vec2::ZERO, &icons);
        });
        icons.0.get() > 0
    }
}

#[derive(Default)]
struct Counting(std::cell::Cell<usize>);

impl IconSource for Counting {
    fn paint(&self, p: &egui::Painter, rect: Rect, item: mw_items::ItemId, color: egui::Color32) {
        self.0.set(self.0.get() + 1);
        FlatIcons.paint(p, rect, item, color);
    }
}

#[test]
fn unchanged_commands_are_not_painted_again() {
    let r = Rig::new();
    assert!(r.repainted(50.));
    assert!(!r.repainted(50.), "命令没变就沿用");
    assert!(!r.repainted(50.));
    assert!(r.repainted(51.), "命令变了要重画");
    assert!(!r.repainted(51.));
}

fn first_text(shapes: &[ClippedShape]) -> Arc<egui::Galley> {
    shapes
        .iter()
        .find_map(|c| match &c.shape {
            Shape::Text(t) => Some(t.galley.clone()),
            _ => None,
        })
        .expect("界面里有文字")
}

#[test]
fn cached_drawing_equals_direct_drawing_through_every_change() {
    let r = Rig::new();
    let zero = Vec2::ZERO;
    for _ in 0..3 {
        r.check(50., 1., zero, 1.);
    }
    r.check(49., 1., zero, 1.);
    r.check(49., 2., zero, 1.);
    r.check(49., 2., vec2(7., 3.), 1.);
    for _ in 0..2 {
        r.check(49., 2., vec2(7., 3.), 1.5);
    }
    r.check(50., 1., zero, 1.);
}

#[test]
fn a_rebuilt_font_atlas_lays_the_text_out_again() {
    let r = Rig::new();
    let zero = Vec2::ZERO;
    r.check(50., 1., zero, 1.);
    r.check(50., 1., zero, 1.);
    let old = first_text(&r.check(50., 1., zero, 1.));
    // 照常画界面的同一帧里用大字号把图集撑满，下一帧开头 egui 就会整张重建。
    let fill = |p: &egui::Painter| {
        for px in 60..400 {
            let font = FontId::proportional(px as f32);
            let text = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklm";
            let _ = p.layout_no_wrap(text.into(), font, egui::Color32::WHITE);
            if p.ctx().fonts(|f| f.font_atlas_fill_ratio()) > 0.8 {
                return;
            }
        }
        panic!("测试要让图集真的填满");
    };
    frame(&r.cached, 1., |p| {
        let mut cache = r.cache.borrow_mut();
        cache.paint(p, &mut commands(50.), 1., zero, &FlatIcons);
        fill(p);
    });
    frame(&r.direct, 1., fill);
    let new = first_text(&r.check(50., 1., zero, 1.));
    assert!(!Arc::ptr_eq(&old, &new), "旧排版的字形坐标已经作废");
}
