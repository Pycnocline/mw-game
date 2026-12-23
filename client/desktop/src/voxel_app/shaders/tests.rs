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
