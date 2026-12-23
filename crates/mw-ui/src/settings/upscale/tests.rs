//! 渲染比例、超分和插帧选项的取值与存盘。

use super::super::Settings;
use super::*;

#[test]
fn sliders_round_trip_and_files_are_clamped() {
    let mut s = Settings::default();
    for scale in (SCALE.0..=SCALE.1).step_by(usize::from(SCALE.2)) {
        s.upscale.scale = Some(scale);
        let t = s.fraction(Field::RenderScale);
        s.upscale.scale = Some(50);
        s.set_fraction(Field::RenderScale, t);
        assert_eq!(s.upscale.scale, Some(scale));
    }
    let s = Settings::from_json(r#"{"upscale": {"scale": 7, "sharpness": 9}}"#).unwrap();
    assert_eq!((s.upscale.scale, s.upscale.sharpness), (Some(35), 1.0));
    assert_eq!(s.upscale.temporal, None);
}

#[test]
fn upscaling_is_a_switch() {
    let mut s = Settings::default();
    assert!(Settings::is_toggle(Field::Upscale));
    s.toggle(Field::Upscale);
    assert_eq!(s.upscale.temporal, Some(true));
    assert_eq!(s.fraction(Field::Upscale), 1.0);
}

#[test]
fn lowering_the_scale_turns_upscaling_on_until_the_player_chooses() {
    let mut s = Settings::default();
    assert!(!s.upscale.temporal());
    s.upscale.scale = Some(65);
    assert!(s.upscale.temporal());
    assert!(!s.upscale.blurry());
    s.upscale.temporal = Some(true);
    s.toggle(Field::Upscale);
    s.upscale.scale = Some(50);
    assert!(!s.upscale.temporal() && s.upscale.blurry());
    let back = Settings::from_json(&s.to_json()).unwrap();
    assert_eq!(back.upscale, s.upscale);
}

#[test]
fn automatic_scale_follows_the_client_and_survives_saving() {
    let mut s = Settings::default();
    assert_eq!(s.upscale.scale, Some(100), "没选过时仍是原生分辨率");
    s.set_fraction(Field::RenderScale, 1.0);
    assert_eq!((s.upscale.scale, s.upscale.scale()), (None, 100));
    assert!(!s.upscale.temporal());
    s.upscale.auto_scale = 67;
    assert_eq!(s.upscale.scale(), 67);
    assert!(s.upscale.temporal());
    assert_eq!(s.fraction(Field::RenderScale), 1.0);
    let back = Settings::from_json(&s.to_json()).unwrap();
    assert_eq!((back.upscale.scale, back.upscale.auto_scale), (None, 100));
}

#[test]
fn the_method_is_kept_by_name_but_needs_its_library() {
    let mut s = Settings::default();
    assert_eq!(s.upscale.method(), UpscaleMethod::Own);
    s.toggle(Field::UpscaleMethod);
    assert_eq!(s.upscale.method, UpscaleMethod::General, "没有库文件时跳过");
    assert!(s.to_json().contains("\"general\""));
    assert_eq!(
        Settings::from_json(&s.to_json()).unwrap().upscale,
        s.upscale
    );

    s.upscale.xess_installed = true;
    s.toggle(Field::UpscaleMethod);
    assert_eq!(s.upscale.method, UpscaleMethod::Ai);
    s.toggle(Field::UpscaleMethod);
    s.toggle(Field::UpscaleMethod);
    assert!(s.to_json().contains("xess_sr"));
    let mut back = Settings::from_json(&s.to_json()).unwrap();
    assert_eq!(back.upscale.method, UpscaleMethod::XessSr);
    assert_eq!(back.upscale.method(), UpscaleMethod::Own);
    back.upscale.xess_installed = true;
    assert_eq!(back.upscale.method(), UpscaleMethod::XessSr);
    back.toggle(Field::UpscaleMethod);
    assert_eq!(back.upscale.method, UpscaleMethod::General);
    let s = Settings::from_json(r#"{"upscale": {"method": "later"}}"#).unwrap();
    assert_eq!(s.upscale.method, UpscaleMethod::Own);
}

#[test]
fn smoothing_is_on_when_the_shaders_need_it_until_the_player_chooses() {
    let mut u = UpscaleSettings {
        needs_smoothing: true,
        ..Default::default()
    };
    assert!(u.temporal());
    assert_eq!(u.method(), UpscaleMethod::Own);
    // 换算法就是玩家在做主，开关保持打开。
    u.toggle_method();
    assert_eq!(
        (u.temporal, u.method()),
        (Some(true), UpscaleMethod::General)
    );
    u.toggle();
    assert!(!u.temporal());
    u = UpscaleSettings::default();
    assert!(!u.temporal(), "其他档位照旧");
}

#[test]
fn generating_frames_brings_upscaling_along() {
    let mut s = Settings::default();
    assert!(!s.upscale.generating(), "默认不插帧");
    s.toggle(Field::FrameGen);
    assert!(s.upscale.generating() && s.upscale.temporal());
    let back = Settings::from_json(&s.to_json()).unwrap();
    assert_eq!(back.upscale, s.upscale);
    s.toggle(Field::Upscale);
    assert!(!s.upscale.generating(), "没有运动信息，插不了");
    s.toggle(Field::FrameGen);
    assert!(s.upscale.generating());
    s.toggle(Field::FrameGen);
    assert!(!s.upscale.generating() && s.upscale.temporal());
}

#[test]
fn selecting_ai_enables_temporal_without_replacing_other_preferences() {
    let mut s = Settings::default();
    s.upscale.temporal = Some(false);
    s.upscale.scale = None;
    s.upscale.auto_scale = 70;
    s.upscale.sharpness = 0.65;
    s.upscale.generate = true;
    s.toggle(Field::UpscaleMethod);
    assert!(!s.upscale.temporal());
    s.toggle(Field::UpscaleMethod);
    assert!(s.upscale.temporal() && s.upscale.ai_active());
    assert_eq!(s.upscale.scale(), 50);
    assert_eq!(s.value_text(Field::RenderScale), "50%");
    assert_eq!(s.fraction(Field::RenderScale), 3. / f32::from(STEPS));
    assert!(!s.upscale.generating());
    assert_eq!(s.upscale.sharpness(), 0.);
    assert_eq!(s.fraction(Field::Sharpness), 0.);
    s.set_fraction(Field::RenderScale, 0.);
    s.set_fraction(Field::Sharpness, 1.);
    s.toggle(Field::FrameGen);
    let mut back = Settings::from_json(&s.to_json()).unwrap();
    assert_eq!(back.upscale.method(), UpscaleMethod::Ai);
    assert_eq!(back.upscale.scale(), 50);
    assert_eq!(back.upscale.scale, None);
    back.toggle(Field::UpscaleMethod);
    assert_eq!(back.upscale.method(), UpscaleMethod::Own);
    assert!(back.upscale.generating());
    assert_eq!(back.upscale.sharpness(), 0.65);
    assert_eq!(back.upscale.scale(), 100);
}

#[test]
fn turning_ai_off_restores_the_scale_and_keeps_the_method() {
    let mut s = Settings::from_json(r#"{"upscale":{"method":"ai"}}"#).unwrap();
    s.upscale.needs_smoothing = true;
    assert_eq!(s.upscale.method(), UpscaleMethod::Ai);
    assert!(s.upscale.temporal());
    s.toggle(Field::Upscale);
    assert_eq!(s.upscale.scale(), 100);
    assert!(!s.upscale.ai_active());
    s.toggle(Field::FrameGen);
    assert!(!s.upscale.generate && !s.upscale.temporal());
    s.set_fraction(Field::RenderScale, 0.);
    assert_eq!(s.upscale.scale(), SCALE.0);
    s.toggle(Field::Upscale);
    assert!(s.upscale.ai_active());
    assert_eq!(s.upscale.scale(), 50);
}
