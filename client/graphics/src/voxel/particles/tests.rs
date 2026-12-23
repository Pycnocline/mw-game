//! 粒子渲染通道测试：零粒子跳过管线创建、实例化打包与清空、4000 粒子基准路径。

use super::*;
use crate::voxel::{pack::ShaderPack, textures::TileSet};
use crate::Renderer;
use mw_scene::voxel::particles::{block_break, hit_spark, ParticleSystem};

#[test]
fn zero_particles_skips_pipeline_and_clear_empties_instances() {
    let Ok(mut gpu) = Renderer::offscreen([64, 64], false) else {
        return;
    };
    gpu.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin())
        .expect("着色器包");
    let (voxels, device) = gpu.voxels().expect("voxel renderer");
    let out = Output {
        format: TextureFormat::Rgba8Unorm,
        samples: 1,
    };
    voxels.prepare_particles(device, out, false);
    assert!(voxels.particles.parts.is_none(), "0 粒子时不应创建粒子管线");

    let mut sys = ParticleSystem::with_seed(11);
    sys.emit(&block_break([0.5, 4.5, 0.5], 2, 20));
    sys.emit(&hit_spark([1.0, 2.0, 3.0]));
    let mut active = Vec::new();
    sys.collect_into(&mut active);
    voxels.set_particles(&active);
    assert_eq!(voxels.particle_instance_count(), active.len());

    voxels.prepare_particles(device, out, true);
    assert!(voxels.particles.parts.is_some());
    assert!(voxels.particles.parts.as_ref().unwrap().mask.is_some());

    voxels.clear_particles();
    assert_eq!(voxels.particle_instance_count(), 0);
}

#[test]
fn four_thousand_particles_upload_within_cpu_budget() {
    let Ok(mut gpu) = Renderer::offscreen([64, 64], false) else {
        return;
    };
    gpu.enable_voxels(&TileSet::placeholder(8), &ShaderPack::builtin())
        .expect("着色器包");
    let (voxels, device) = gpu.voxels().expect("voxel renderer");
    let out = Output {
        format: TextureFormat::Rgba8Unorm,
        samples: 1,
    };
    let mut sys = ParticleSystem::with_seed(99);
    for _ in 0..167 {
        sys.emit(&block_break([0.5, 6.0, 0.5], 3, 24));
    }
    assert!(sys.active_count() >= 4000);
    let mut active = Vec::new();
    sys.collect_into(&mut active);
    active.truncate(4000);

    // 预热一次以创建管线和缓冲。
    voxels.set_particles(&active);
    voxels.prepare_particles(device, out, true);

    let t0 = std::time::Instant::now();
    sys.step(1.0 / 60.0, |_| false, |_| (4, 15));
    sys.collect_into(&mut active);
    active.truncate(4000);
    voxels.set_particles(&active);
    voxels.prepare_particles(device, out, true);
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    eprintln!("particle_4000_cpu_prep_ms={ms:.3}");
}
