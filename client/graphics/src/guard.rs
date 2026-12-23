//! 显卡资源创建与管线编译的统一错误捕获作用域。
use wgpu::{Device, ErrorFilter};

/// 在 `wgpu` 错误作用域内执行 `make`，同时捕获校验、后端内部编译和显存不足三类错误。
///
/// 按后进先出顺序推入与弹出作用域；任一作用域收到错误即转为 `Err(String)` 返回，
/// 避免未捕获错误触发默认错误处理而中止进程。
pub fn guarded<T>(device: &Device, make: impl FnOnce() -> T) -> Result<T, String> {
    let misuse = device.push_error_scope(ErrorFilter::Validation);
    let internal = device.push_error_scope(ErrorFilter::Internal);
    let memory = device.push_error_scope(ErrorFilter::OutOfMemory);
    let made = make();
    let memory = pollster::block_on(memory.pop());
    let internal = pollster::block_on(internal.pop());
    let misuse = pollster::block_on(misuse.pop());
    match memory.or(internal).or(misuse) {
        Some(e) => Err(e.to_string()),
        None => Ok(made),
    }
}

#[cfg(test)]
mod tests {
    use super::guarded;
    use crate::device::Screen;
    use crate::UpscaleMethod;
    use wgpu::*;

    fn test_device() -> Option<(Device, bool)> {
        let screen = Screen::open(None, [64, 64], false, UpscaleMethod::General).ok()?;
        let is_metal = screen.gpu.backend == "metal";
        Some((screen.device, is_metal))
    }

    #[test]
    fn guarded_captures_validation_errors_without_panicking() {
        let Some((device, _)) = test_device() else {
            return;
        };
        let err = guarded(&device, || {
            let _ = device.create_shader_module(ShaderModuleDescriptor {
                label: Some("broken wgsl"),
                source: ShaderSource::Wgsl("not valid wgsl".into()),
            });
        })
        .expect_err("非法 WGSL 应被 guarded 捕获而非 panic");
        assert!(!err.is_empty());
    }

    #[test]
    fn guarded_captures_metal_internal_shader_compile_error() {
        let Some((device, is_metal)) = test_device() else {
            return;
        };
        if !is_metal {
            return;
        }
        // 在 Metal 后端构造已知会触发 Naga MSL 生成 float3x3 * packed_float3 的合法 WGSL，
        // 确认 CreateRenderPipelineError::Internal 被 ErrorFilter::Internal 接住而不 panic。
        let wgsl = r#"
struct Texel { own: vec3<f32>, wide: f32 }
fn make_texel(p: vec3<f32>) -> Texel { return Texel(p, 1.0); }
@vertex fn vs() -> @builtin(position) vec4<f32> { return vec4<f32>(0.0, 0.0, 0.0, 1.0); }
@fragment fn fs(@builtin(position) clip: vec4<f32>) -> @location(0) vec4<f32> {
    let t = make_texel(clip.xyz);
    let m = mat3x3<f32>(vec3(1.0, 0.0, 0.0), vec3(0.0, 1.0, 0.0), vec3(0.0, 0.0, 1.0));
    let v = m * (t.own - clip.xyz);
    return vec4<f32>(v, 1.0);
}
"#;
        let result = guarded(&device, || {
            let module = device.create_shader_module(ShaderModuleDescriptor {
                label: Some("metal internal repro"),
                source: ShaderSource::Wgsl(wgsl.into()),
            });
            let _ = device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some("metal internal repro"),
                layout: None,
                vertex: VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(FragmentState {
                    module: &module,
                    entry_point: Some("fs"),
                    targets: &[Some(TextureFormat::Rgba8Unorm.into())],
                    compilation_options: Default::default(),
                }),
                cache: None,
                multiview_mask: None,
            });
        });
        assert!(
            result.is_err(),
            "Metal 后端管线内部编译错误必须由 guarded 返回 Err 而非 panic"
        );
    }
}
