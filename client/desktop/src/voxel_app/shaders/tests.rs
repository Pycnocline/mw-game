use super::*;
use mw_graphics::voxel::{pack::ShaderPack, textures::TileSet};

#[test]
fn the_top_tier_falls_back_to_high_without_room() {
    let Ok(mut gpu) = Renderer::offscreen([64, 64], false) else {
        return;
    };
    gpu.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin())
        .expect("着色器包");
    let on = |gpu: &mut Renderer| gpu.voxels().map(|(v, _)| v.tier());
    let full = |_: &Renderer| Err("装不下".to_owned());
    assert_eq!(settle(&mut gpu, ShaderTier::Top, full), ShaderTier::High);
    assert_eq!(on(&mut gpu), Some(Tier::High));
    let got = settle(&mut gpu, ShaderTier::Top, Renderer::room_for_top);
    assert_eq!((got, on(&mut gpu)), (ShaderTier::Top, Some(Tier::Top)));
}

#[test]
fn a_failed_tier_steps_down_one_at_a_time() {
    use ShaderTier::{High, Low, Standard, Top};
    assert_eq!(steps(Top), [Top, High, Low, Standard]);
    assert_eq!(steps(High), [High, Low, Standard]);
    assert_eq!(steps(Low), [Low, Standard]);
}

#[test]
fn ai_is_explicit_and_uses_half_resolution() {
    let settings = Settings::from_json(r#"{"upscale":{"method":"ai","scale":80}}"#).unwrap();
    assert_eq!(method(&settings), UpscaleMethod::Ai);
    assert!(settings.upscale.temporal());
    assert_eq!(settings.upscale.scale(), 50);
    assert_eq!(settings.upscale.sharpness(), 0.);
}

fn state(setting: ShaderTier, forced: bool, settled: Option<ShaderTier>) -> Shaders {
    Shaders {
        setting,
        forced,
        settled,
        roomy: 0,
        warned: false,
        refusal_shown: None,
        unavailable: false,
        auto: Default::default(),
    }
}

#[test]
fn failed_in_game_switch_updates_settings_and_requests_persist() {
    let mut shaders = state(ShaderTier::High, false, None);
    let mut settings = Settings {
        shaders: ShaderTier::Top,
        ..Default::default()
    };
    let (fallback, persist) = shaders.sync_tier(&mut settings, |_| ShaderTier::High);
    assert_eq!((fallback, persist), (Some(ShaderTier::High), true));
    assert_eq!(settings.shaders, ShaderTier::High);
    assert_eq!(shaders.setting, ShaderTier::High);
    let roundtrip = Settings::from_json(&settings.to_json()).unwrap();
    assert_eq!(roundtrip.shaders, ShaderTier::High);
}

#[test]
fn failed_startup_saved_tier_writes_back_fallback() {
    let mut shaders = state(ShaderTier::Top, false, Some(ShaderTier::High));
    let mut settings = Settings {
        shaders: ShaderTier::Top,
        ..Default::default()
    };
    let (fallback, persist) = shaders.sync_tier(&mut settings, |_| unreachable!());
    assert_eq!((fallback, persist), (Some(ShaderTier::High), true));
    assert_eq!(settings.shaders, ShaderTier::High);
    assert_eq!(shaders.setting, ShaderTier::High);
}

#[test]
fn failed_cli_forced_tier_keeps_saved_setting_untouched() {
    let mut shaders = state(ShaderTier::Standard, true, Some(ShaderTier::High));
    let mut settings = Settings {
        shaders: ShaderTier::Standard,
        ..Default::default()
    };
    let (fallback, persist) = shaders.sync_tier(&mut settings, |_| unreachable!());
    assert_eq!((fallback, persist), (Some(ShaderTier::High), false));
    assert_eq!(settings.shaders, ShaderTier::Standard);
    assert_eq!(shaders.setting, ShaderTier::Standard);
}
