//! 画质切换的状态变化。需要设备的部分在没有显卡的机器上自动跳过。
use super::*;
use crate::device::Screen;
use crate::pipeline::Passes;
use crate::upscale::{self, Source};
use std::time::Duration;

const ON: Quality = Quality {
    scale: 0.5,
    temporal: true,
    sharpness: 0.3,
    method: Method::General,
};

#[test]
fn quality_is_clamped() {
    let c = Quality {
        scale: 0.1,
        temporal: true,
        sharpness: f32::NAN,
        ..Default::default()
    }
    .clamped();
    assert_eq!((c.scale, c.sharpness), (Quality::MIN_SCALE, 0.));
    assert_eq!(Quality::default().clamped(), Quality::default());
}

fn advance(stage: &mut Stage, s: &Screen, p: &Passes, source: &Source) {
    let recipe = || Recipe {
        passes: p.layouts.clone(),
        voxels: None,
    };
    stage.advance(&s.device, &s.queue, source, recipe, false);
}

/// 编译在后台进行：等待期间每帧都能用普通放大出画面，编好后自动换上。
#[test]
fn building_never_blocks_and_then_switches() {
    let size = [512, 512];
    let Ok(s) = Screen::open(None, size, false, crate::UpscaleMethod::General) else {
        return;
    };
    let p = Passes::new(&s.device);
    let mut stage = Stage::new(&s.device, size, s.output(), &p.layouts);
    stage.set_quality(ON);
    if upscale::missing(&s.device, &s.upscalers, Method::General).is_some() {
        return;
    }
    advance(&mut stage, &s, &p, &s.upscalers);
    assert!(!stage.fit(&s.device, &s.queue, size), "还没编好");
    assert_eq!(stage.targets.render, [256, 256], "先用普通放大");
    let start = Instant::now();
    while !matches!(stage.temporal, Temporal::Ready(_)) {
        assert_eq!(stage.problem(), None);
        assert!(start.elapsed() < Duration::from_secs(60));
        std::thread::sleep(Duration::from_millis(5));
        advance(&mut stage, &s, &p, &s.upscalers);
    }
    assert!(stage.fit(&s.device, &s.queue, size));
    assert!(!stage.fit(&s.device, &s.queue, [64, 64]), "窗口太小时不用");
    assert!(stage.fit(&s.device, &s.queue, size));
    stage.set_quality(Quality::default());
    assert!(!stage.fit(&s.device, &s.queue, size));
    assert!(stage.targets.scene.is_none(), "原生比例直接画到窗口");
}

#[test]
fn an_unsupported_backend_scales_plainly_and_says_why() {
    let size = [512, 512];
    let Ok(s) = Screen::open(None, size, false, crate::UpscaleMethod::General) else {
        return;
    };
    let p = Passes::new(&s.device);
    let mut stage = Stage::new(&s.device, size, s.output(), &p.layouts);
    stage.set_quality(ON);
    advance(&mut stage, &s, &p, &Source::general(Backend::Gl));
    assert!(stage.problem().is_some());
    assert!(!stage.fit(&s.device, &s.queue, size));
    assert_eq!(stage.targets.render, [256, 256]);
}

/// 通用算法用不了的后端自动用自研的；游戏里改选算法、窗口没变时也要换得过去。
#[test]
fn own_upscaler_covers_other_backends_and_can_be_switched_to() {
    let size = [512, 512];
    let Ok(s) = Screen::open(None, size, false, crate::UpscaleMethod::General) else {
        return;
    };
    let p = Passes::new(&s.device);
    let mut stage = Stage::new(&s.device, size, s.output(), &p.layouts);
    let mut run = |method, source: &Source| {
        stage.set_quality(Quality { method, ..ON });
        let recipe = || Recipe {
            passes: p.layouts.clone(),
            voxels: None,
        };
        stage.advance(&s.device, &s.queue, source, recipe, true);
        assert_eq!(stage.problem(), None);
        assert!(stage.fit(&s.device, &s.queue, size));
        stage.method()
    };
    let other = Source::general(Backend::Dx12);
    assert_eq!(run(Method::General, &other), Some(Method::Own));
    if s.upscalers.general_missing(&s.device).is_none() {
        assert_eq!(run(Method::Own, &s.upscalers), Some(Method::Own));
        assert_eq!(run(Method::General, &s.upscalers), Some(Method::General));
        assert_eq!(run(Method::Own, &s.upscalers), Some(Method::Own));
    }
}

/// 无需真的等待 45 秒，分别覆盖窗口轮询和离屏等待。
#[test]
fn ai_timeout_falls_back_and_does_not_stick_to_the_next_selection() {
    let size = [512, 512];
    let Ok(s) = Screen::open(None, size, false, Method::General) else {
        return;
    };
    let p = Passes::new(&s.device);
    let mut stage = Stage::new(&s.device, size, s.output(), &p.layouts);
    let recipe = || Recipe {
        passes: p.layouts.clone(),
        voxels: None,
    };
    for wait in [false, true] {
        stage.set_quality(Quality {
            method: Method::Ai,
            ..ON
        });
        let (_send, receive) = std::sync::mpsc::channel();
        stage.temporal = Temporal::Building(receive, Instant::now() - Duration::from_secs(60));
        stage.advance(&s.device, &s.queue, &s.upscalers, recipe, wait);
        assert_eq!(stage.refused(), Some("实验超分准备超时"));
        assert_eq!(stage.method(), None);
        stage.advance(&s.device, &s.queue, &s.upscalers, recipe, true);
        assert!(stage.fit(&s.device, &s.queue, size));
        assert_eq!(stage.method(), Some(Method::Own));
        assert_eq!(stage.problem(), None);
        stage.fail("自研也不可用".into());
        assert_eq!(stage.problem(), Some("自研也不可用"));
        assert!(!stage.fit(&s.device, &s.queue, size));
        stage.set_quality(Quality::default());
        assert_eq!(stage.refused(), None);
        assert_eq!(stage.problem(), None);
    }
}
