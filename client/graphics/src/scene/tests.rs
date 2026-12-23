//! 命令缓冲的先后次序。没有合适显卡的机器上自动跳过。
use super::*;
use crate::upscale::{Inputs, Upscaler};
use crate::Quality;

/// 把真正的放大录进单独的命令缓冲，模仿只能自己开编码器的算法。
struct Detached {
    device: Device,
    inner: Box<dyn Upscaler>,
}

impl Upscaler for Detached {
    fn resize(&mut self, queue: &Queue, render: [u32; 2], display: [u32; 2]) {
        self.inner.resize(queue, render, display);
    }

    fn record(
        &mut self,
        _: &mut CommandEncoder,
        inputs: &Inputs<'_>,
    ) -> Result<Option<CommandBuffer>, String> {
        let mut own = self.device.create_command_encoder(&Default::default());
        if let Some(cmd) = self.inner.record(&mut own, inputs)? {
            return Ok(Some(cmd));
        }
        Ok(Some(own.finish()))
    }
}

/// 占位，只在换掉真正的实现时用一下。
struct Nothing;

impl Upscaler for Nothing {
    fn resize(&mut self, _: &Queue, _: [u32; 2], _: [u32; 2]) {}

    fn record(
        &mut self,
        _: &mut CommandEncoder,
        _: &Inputs<'_>,
    ) -> Result<Option<CommandBuffer>, String> {
        Err("占位".into())
    }
}

fn last_frame(detached: bool) -> Option<Vec<u8>> {
    let mut r = Renderer::offscreen([512, 320], false).ok()?;
    r.set_quality(Quality {
        scale: 0.5,
        temporal: true,
        sharpness: 0.,
        ..Default::default()
    });
    let name = format!("mw-order-{}-{detached}.png", std::process::id());
    let path = std::env::temp_dir().join(name);
    for n in 0..4 {
        let cube = mw_scene::scene::Cube {
            center: [f64::from(n as f32 * 0.1), 0., -5.],
            size: [1.; 3],
            color: 0xe9954e,
            glow: 0.,
        };
        let frame = Frame {
            eye: glam::DVec3::ZERO,
            forward: glam::Vec3::NEG_Z,
            up: glam::Vec3::Y,
            seconds: 0.,
            landscape: &[],
            structures: &[],
            revision: 1,
            moving: &[cube],
            fov: 60.,
            far: 200.,
        };
        let ctx = egui::Context::default();
        let output = ctx.run_ui(Default::default(), |_| {});
        r.draw(&frame, &ctx, output, Some(&path)).expect("绘制");
        if let Some(why) = r.stage.problem() {
            eprintln!("跳过：{why}");
            return None;
        }
        if n == 0 && detached {
            let device = r.screen.device.clone();
            let (kit, _) = r.stage.kit().expect("离屏时第一帧就编好");
            let inner = std::mem::replace(&mut kit.upscaler, Box::new(Nothing));
            kit.upscaler = Box::new(Detached { device, inner });
        }
    }
    assert!(r.upscaling());
    let bytes = std::fs::read(&path).expect("截图");
    let _ = std::fs::remove_file(path);
    Some(bytes)
}

/// 单独提交的放大排在运动信息之后、铺到窗口之前，画面与录在一起时逐字节相同。
#[test]
fn a_separate_command_buffer_keeps_its_place() {
    let (Some(together), Some(apart)) = (last_frame(false), last_frame(true)) else {
        return;
    };
    assert!(together == apart);
}

/// 老场景的阴影图用到时才占显存，换大之后照样投影。
#[test]
fn the_old_shadow_map_grows_only_when_something_casts() {
    let Ok(mut r) = Renderer::offscreen([64, 64], false) else {
        return;
    };
    let slab = |y: f32, size: f32| mw_scene::scene::Cube {
        center: [0., y.into(), 0.],
        size: [size, 0.2, size],
        color: 0xffffff,
        glow: 0.,
    };
    let path = std::env::temp_dir().join(format!("mw-shadow-{}.png", std::process::id()));
    let mut shot = |structures: &[mw_scene::scene::Cube], revision| {
        let frame = Frame {
            eye: glam::DVec3::new(0., 1.5, 0.),
            forward: glam::Vec3::new(0., -1., 0.01),
            up: glam::Vec3::Y,
            seconds: 0.,
            landscape: &[],
            structures,
            revision,
            moving: &[slab(0., 8.)],
            fov: 60.,
            far: 200.,
        };
        let ctx = egui::Context::default();
        let output = ctx.run_ui(Default::default(), |_| {});
        r.draw(&frame, &ctx, output, Some(&path)).expect("绘制");
        let bytes = std::fs::read(&path).expect("截图");
        (r.pipelines.shadow.texture().width(), bytes)
    };
    let (before, lit) = shot(&[], 1);
    // 版本号没变就不重画，也不能换成没清过的新图。
    let (same, unchanged) = shot(&[slab(3., 4.)], 1);
    assert!(same == 1 && lit == unchanged);
    let (after, shaded) = shot(&[slab(3., 4.)], 2);
    let (kept, cleared) = shot(&[], 3);
    let _ = std::fs::remove_file(&path);
    assert_eq!((before, after, kept), (1, 2048, 2048));
    assert!(lit != shaded, "头顶的板要投下影子");
    assert!(lit == cleared, "一个像素的空图和整张空图画出来一样");
}
