//! 用替身函数表核对接入：设备要求、调用次序、交出去的参数和失败时的退路。
//! 真正的库只有 Windows 版，这里不需要它。没有 Vulkan 设备的机器上自动跳过。
use super::*;
use crate::pipeline::{Output, PassLayouts, Passes, DEPTH};
use crate::stage::{Quality, Recipe, Stage};
use crate::targets::{texture, MOTION, REACTIVE, WIDE};
use crate::upscale::{Method, Source};
use fake::{log, turn, FAKE};
use std::mem::{offset_of, size_of};

mod fake;

const RENDER: [u32; 2] = [160, 128];
const DISPLAY: [u32; 2] = [320, 256];

/// 按替身的要求创建的设备；机器不满足时为 `None`。
fn device() -> Option<(Device, Queue, Arc<Library>)> {
    let instance = Instance::new(InstanceDescriptor {
        backends: Backends::VULKAN,
        ..InstanceDescriptor::new_without_display_handle()
    });
    let adapter = pollster::block_on(instance.enumerate_adapters(Backends::VULKAN))
        .into_iter()
        .next()?;
    let library = Arc::new(Library::fake(FAKE));
    let desc = DeviceDescriptor {
        required_features: adapter.features() & crate::upscale::shared::FEATURES,
        required_limits: adapter.limits(),
        ..Default::default()
    };
    match open(&adapter, &desc, &library) {
        Ok((device, queue)) => Some((device, queue, library)),
        Err(why) => {
            eprintln!("跳过：{why}");
            None
        }
    }
}

fn inputs([color, depth, motion, reactive, result]: [&Texture; 5], reset: bool) -> Inputs<'_> {
    Inputs {
        color,
        depth,
        motion,
        reactive,
        result,
        moving: false,
        reprojection: glam::Mat4::IDENTITY.to_cols_array(),
        jitter: [0.25, -0.125],
        near: crate::view::NEAR,
        far: crate::view::FAR,
        fovy: 1.,
        delta_ms: 16.,
        sharpness: 0.,
        exposure: None,
        reset,
    }
}

#[test]
fn structures_match_the_sdk_headers() {
    assert_eq!(
        (size_of::<Picture>(), offset_of!(Picture, format)),
        (48, 36)
    );
    assert_eq!((size_of::<Init>(), offset_of!(Init, buffer_heap)), (64, 24));
    assert_eq!(offset_of!(Execute, jitter), 288);
    assert_eq!(offset_of!(Execute, input), 304);
    assert_eq!(size_of::<Execute>(), 360);
}

#[test]
fn a_frame_reaches_the_library_with_the_right_parameters() {
    let _turn = turn(0);
    let Some((device, queue, library)) = device() else {
        return;
    };
    let problem = crate::guarded(&device, || {
        let image = |format, size, extra| {
            let output = Output { format, samples: 1 };
            let usage = TextureUsages::TEXTURE_BINDING | extra;
            texture(&device, "test", size, output, usage)
        };
        let none = TextureUsages::empty();
        let [color, motion, depth, reactive] =
            [WIDE, MOTION, DEPTH, REACTIVE].map(|f| image(f, RENDER, none));
        let result = image(WIDE, DISPLAY, TextureUsages::STORAGE_BINDING);
        let mut upscaler = Xess::new(&device, library, false);
        for reset in [true, false] {
            upscaler.resize(&queue, RENDER, DISPLAY);
            let mut encoder = device.create_command_encoder(&Default::default());
            let inputs = inputs([&color, &depth, &motion, &reactive, &result], reset);
            let own = upscaler.record(&mut encoder, &inputs).expect("录制");
            queue.submit([encoder.finish(), own.expect("单独的命令缓冲")]);
        }
        drop(upscaler);
    });
    assert!(problem.is_ok(), "{problem:?}");
    log(|l| {
        let want = ["create", "init", "execute", "init", "execute", "destroy"];
        assert_eq!(l.steps, want, "上下文只建一次，最后销毁");
        assert_eq!((l.init.preset, l.init.flags), (102, LDR | RESPONSIVE));
        assert_eq!(flags(true), RESPONSIVE, "线性亮度不标成显示空间");
        assert_eq!(l.init.output, Size::from(DISPLAY));
        assert_eq!(l.scale, RENDER.map(|v| v as f32));
        let e = &l.execute;
        assert_eq!((e.input, e.reset), (Size::from(RENDER), 0));
        assert_eq!((e.jitter, e.exposure_scale), ([0.25, -0.125], 1.));
        assert_eq!([e.output.width, e.output.height], DISPLAY);
        assert_eq!(e.depth.range.aspect_mask, vk::ImageAspectFlags::DEPTH);
        assert_eq!(e.exposure.image, vk::Image::null());
    });
}

/// 初始化失败时改用通用算法，画面照常放大，并留下原因。
#[test]
fn a_failing_library_gives_way_to_the_general_method() {
    let _turn = turn(-5);
    let Some((device, queue, library)) = device() else {
        return;
    };
    let source = Source {
        xess: Some(library),
        ..Source::general(Backend::Vulkan)
    };
    if crate::upscale::missing(&device, &source, Method::General).is_some() {
        return;
    }
    let output = Output {
        format: TextureFormat::Rgba8Unorm,
        samples: 1,
    };
    let layouts: PassLayouts = Passes::new(&device).layouts.clone();
    let mut stage = Stage::new(&device, DISPLAY, output, &layouts);
    stage.set_quality(Quality {
        scale: 0.5,
        temporal: true,
        method: Method::XessSr,
        ..Default::default()
    });
    let recipe = || Recipe {
        passes: layouts.clone(),
        voxels: None,
    };
    stage.advance(&device, &queue, &source, recipe, true);
    assert!(stage.fit(&device, &queue, DISPLAY));
    assert_eq!(stage.method(), Some(Method::XessSr));
    let why = {
        let (kit, targets) = stage.kit().unwrap();
        let (images, scene) = (
            targets.temporal.as_ref().unwrap(),
            targets.scene.as_ref().unwrap(),
        );
        let inputs = inputs(
            [
                &scene.texture,
                &targets.depth.texture,
                &images.motion.texture,
                &images.reactive.texture,
                &images.result.texture,
            ],
            true,
        );
        let mut encoder = device.create_command_encoder(&Default::default());
        kit.upscaler.record(&mut encoder, &inputs).err().unwrap()
    };
    stage.fail(why);
    stage.advance(&device, &queue, &source, recipe, true);
    assert!(stage.fit(&device, &queue, DISPLAY));
    assert_eq!(stage.method(), Some(Method::General));
    assert!(stage.refused().unwrap().contains("显存"));
    assert_eq!(stage.problem(), None);
}
