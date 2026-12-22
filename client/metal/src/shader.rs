//! 基于 `naga` 的原生 WGSL → MSL 编译器与 `MTLLibrary` 加载器。
use std::collections::BTreeMap;

use naga::back::msl::{
    self, BindSamplerTarget, BindTarget, EntryPointResources, Options, PipelineOptions,
};
use naga::back::pipeline_constants::process_overrides;
use naga::back::PipelineConstants;
use naga::front::wgsl;
use naga::valid::{Capabilities, ValidationFlags, Validator};
use naga::ResourceBinding;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_foundation::NSString;
use objc2_metal::{MTLCompileOptions, MTLDevice, MTLFunction, MTLLibrary};

use crate::types::CompiledMsl;

/// WGSL 场景着色器源码。
pub(crate) const SCENE_WGSL: &str = include_str!("shaders/scene.wgsl");
/// WGSL 体素区块着色器源码。
pub(crate) const VOXEL_WGSL: &str = include_str!("shaders/voxel.wgsl");
/// WGSL `egui` 界面着色器源码。
pub(crate) const HUD_WGSL: &str = include_str!("shaders/hud.wgsl");
/// WGSL 全屏解析着色器源码。
pub(crate) const BLIT_WGSL: &str = include_str!("shaders/blit.wgsl");

/// 资源绑定槽位定义（用于把 WGSL `@group/@binding` 映射到确定的 Metal 槽位）。
#[derive(Clone, Copy, Debug)]
pub(crate) enum BindingSlot {
    /// 缓冲槽位 `buffer(n)`。
    Buffer(u8),
    /// 纹理槽位 `texture(n)`。
    Texture(u8),
    /// 采样器槽位 `sampler(n)`。
    Sampler(u8),
}

/// 单个 WGSL 资源到 Metal 槽位的映射条目。
#[derive(Clone, Copy, Debug)]
pub(crate) struct ResourceMapEntry {
    pub(crate) group: u32,
    pub(crate) binding: u32,
    pub(crate) slot: BindingSlot,
}

/// 已编译的 `MTLLibrary` 及其入口点名称映射。
pub(crate) struct CompiledLibrary {
    pub(crate) library: Retained<ProtocolObject<dyn MTLLibrary>>,
    pub(crate) msl: CompiledMsl,
}

impl CompiledLibrary {
    /// 按原 WGSL 入口点名称从 `MTLLibrary` 中取出对应的 `MTLFunction`。
    pub(crate) fn function(
        &self,
        wgsl_entry: &str,
    ) -> Result<Retained<ProtocolObject<dyn MTLFunction>>, String> {
        let name = self
            .msl
            .msl_name(wgsl_entry)
            .ok_or_else(|| format!("MSL 编译结果中找不到入口点 {wgsl_entry}"))?;
        let ns = NSString::from_str(name);
        self.library
            .newFunctionWithName(&ns)
            .ok_or_else(|| format!("MTLLibrary 中找不到函数 {name}"))
    }
}

/// 将 WGSL 源码通过 `naga` 校验、展开管线覆盖常量并编译为 MSL 源码。
///
/// 当 `bindings` 为空时，由 `naga` 自动分配资源槽位（兼容任意第三方或共享 WGSL 着色器）。
pub fn compile_wgsl_to_msl(source: &str) -> Result<CompiledMsl, String> {
    compile_wgsl_with_bindings(source, &[])
}

/// 带显式槽位映射的 WGSL → MSL 编译。
pub(crate) fn compile_wgsl_with_bindings(
    source: &str,
    bindings: &[ResourceMapEntry],
) -> Result<CompiledMsl, String> {
    let module = wgsl::parse_str(source)
        .map_err(|e| format!("解析 WGSL 失败: {}", e.emit_to_string(source)))?;
    let mut validator = Validator::new(ValidationFlags::all(), Capabilities::all());
    let info = validator
        .validate(&module)
        .map_err(|e| format!("校验 WGSL 失败: {e:?}"))?;
    let (module, info) = process_overrides(&module, &info, None, &PipelineConstants::default())
        .map_err(|e| format!("展开 WGSL 覆盖常量失败: {e:?}"))?;

    let mut per_entry_point_map = BTreeMap::new();
    if !bindings.is_empty() {
        let mut map = BTreeMap::new();
        for entry in bindings {
            let key = ResourceBinding {
                group: entry.group,
                binding: entry.binding,
            };
            let target = match entry.slot {
                BindingSlot::Buffer(idx) => BindTarget {
                    buffer: Some(idx),
                    ..Default::default()
                },
                BindingSlot::Texture(idx) => BindTarget {
                    texture: Some(idx),
                    ..Default::default()
                },
                BindingSlot::Sampler(idx) => BindTarget {
                    sampler: Some(BindSamplerTarget::Resource(idx)),
                    ..Default::default()
                },
            };
            map.insert(key, target);
        }
        for ep in &module.entry_points {
            per_entry_point_map.insert(
                ep.name.clone(),
                EntryPointResources {
                    resources: map.clone(),
                    ..Default::default()
                },
            );
        }
    }

    let options = Options {
        lang_version: (2, 4),
        per_entry_point_map,
        fake_missing_bindings: bindings.is_empty(),
        ..Default::default()
    };
    let pipeline_options = PipelineOptions::default();
    let (msl_source, translation) = msl::write_string(&module, &info, &options, &pipeline_options)
        .map_err(|e| format!("生成 MSL 失败: {e:?}"))?;

    let mut entry_points = Vec::with_capacity(module.entry_points.len());
    for (ep, translated) in module
        .entry_points
        .iter()
        .zip(translation.entry_point_names.into_iter())
    {
        let msl_name = translated.map_err(|e| format!("入口点 {} 编译失败: {e:?}", ep.name))?;
        entry_points.push((ep.name.clone(), msl_name));
    }

    Ok(CompiledMsl {
        source: msl_source,
        entry_points,
    })
}

/// 将 WGSL 源码编译为实机可用的 `MTLLibrary`。
pub(crate) fn compile_library(
    device: &ProtocolObject<dyn MTLDevice>,
    wgsl_source: &str,
    bindings: &[ResourceMapEntry],
) -> Result<CompiledLibrary, String> {
    let msl = compile_wgsl_with_bindings(wgsl_source, bindings)?;
    let ns_source = NSString::from_str(&msl.source);
    let opts = MTLCompileOptions::new();
    let library = device
        .newLibraryWithSource_options_error(&ns_source, Some(&opts))
        .map_err(|e| format!("编译 MTLLibrary 失败: {e}\n--- MSL ---\n{}", msl.source))?;
    Ok(CompiledLibrary { library, msl })
}
