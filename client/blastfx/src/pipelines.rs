//! 推演各步的着色器和管线。
use wgpu::*;

const COMMON: &str = include_str!("shaders/common.wgsl");

/// 推演各步，按先后排。
pub struct Pipelines {
    pub wall: ComputePipeline,
    pub seed: ComputePipeline,
    pub curl: ComputePipeline,
    pub force: ComputePipeline,
    pub spread: ComputePipeline,
    pub relax: ComputePipeline,
    pub settle: ComputePipeline,
    pub once: ComputePipeline,
    pub again: ComputePipeline,
    pub shine: ComputePipeline,
    pub lamps: ComputePipeline,
    pub bricks: ComputePipeline,
}

/// 推演用的源码：方块、注入、旋度、受力、流出、压力、减压力、搬运、光。
fn sources() -> [String; 9] {
    [
        include_str!("shaders/wall.wgsl"),
        include_str!("shaders/seed.wgsl"),
        include_str!("shaders/curl.wgsl"),
        include_str!("shaders/force.wgsl"),
        include_str!("shaders/spread.wgsl"),
        include_str!("shaders/relax.wgsl"),
        include_str!("shaders/settle.wgsl"),
        include_str!("shaders/carry.wgsl"),
        include_str!("shaders/shine.wgsl"),
    ]
    .map(|s| [COMMON, s].concat())
}

impl Pipelines {
    /// 编好每一步。
    pub fn new(device: &Device) -> Self {
        let make = |source: &str, entry: &str| {
            let module = device.create_shader_module(ShaderModuleDescriptor {
                label: Some("blast"),
                source: ShaderSource::Wgsl(source.into()),
            });
            device.create_compute_pipeline(&ComputePipelineDescriptor {
                label: Some(entry),
                layout: None,
                module: &module,
                entry_point: Some(entry),
                compilation_options: PipelineCompilationOptions::default(),
                cache: None,
            })
        };
        let [wall, seed, curl, force, spread, relax, settle, carry, shine] = sources();
        Self {
            wall: make(&wall, "main"),
            seed: make(&seed, "main"),
            curl: make(&curl, "main"),
            force: make(&force, "main"),
            spread: make(&spread, "main"),
            relax: make(&relax, "main"),
            settle: make(&settle, "main"),
            once: make(&carry, "once"),
            again: make(&carry, "again"),
            shine: make(&shine, "spread"),
            lamps: make(&shine, "lamps"),
            bricks: make(&shine, "bricks"),
        }
    }
}

#[cfg(test)]
mod tests {
    use mw_graphics::shader_check::{unlisted, validate};
    use std::path::Path;

    #[test]
    fn every_shader_is_valid() {
        let mut all = super::sources().to_vec();
        all.push(crate::draw::source());
        for source in &all {
            validate(source).unwrap_or_else(|e| panic!("{e}"));
        }
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let missing = unlisted(&src, &all).expect("读源码目录");
        assert!(missing.is_empty(), "没有登记到清单里：{missing:?}");
    }
}
