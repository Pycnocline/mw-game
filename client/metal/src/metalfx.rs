//! 原生 MetalFX 引擎：在单帧 `MTLCommandBuffer` 上直接编码时域/空间超分与帧插值。
pub(crate) mod interpolate;
pub(crate) mod spatial;
pub(crate) mod temporal;

use objc2::runtime::{AnyClass, ProtocolObject};
use objc2_foundation::{NSBundle, NSString};
use objc2_metal::{MTLCommandBuffer, MTLDevice, MTLTexture};

use crate::targets::{CameraStep, Targets};
use crate::types::UpscaleMode;

use self::interpolate::{InterpolateInputs, NativeFrameInterpolator};
use self::spatial::NativeSpatialScaler;
use self::temporal::{NativeTemporalScaler, TemporalInputs};

const METALFX_FRAMEWORK: &str = "/System/Library/Frameworks/MetalFX.framework";

/// 探测到的本机 MetalFX 能力。
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct MetalFxCaps {
    pub(crate) temporal: bool,
    pub(crate) spatial: bool,
    pub(crate) frame_interpolation: bool,
}

/// 运行时动态载入系统 `MetalFX.framework`，按名称查询 Objective-C 类。
pub(crate) fn load_class(name: &std::ffi::CStr) -> Option<&'static AnyClass> {
    if let Some(cls) = AnyClass::get(name) {
        return Some(cls);
    }
    let bundle = NSBundle::bundleWithPath(&NSString::from_str(METALFX_FRAMEWORK))?;
    // SAFETY: 仅载入苹果系统自带框架，不包含自定义初始化代码。
    if !unsafe { bundle.load() } {
        return None;
    }
    AnyClass::get(name)
}

/// 探测给定 `MTLDevice` 对三类原生 MetalFX 效果的支持情况。
pub(crate) fn probe_support(device: &ProtocolObject<dyn MTLDevice>) -> MetalFxCaps {
    MetalFxCaps {
        temporal: NativeTemporalScaler::is_supported(device),
        spatial: NativeSpatialScaler::is_supported(device),
        frame_interpolation: NativeFrameInterpolator::is_supported(device),
    }
}

/// 管理当前分辨率下的原生 MetalFX 缩放器与插帧器实例。
pub(crate) struct MetalFxEngine {
    temporal: Option<NativeTemporalScaler>,
    spatial: Option<NativeSpatialScaler>,
    interpolator: Option<NativeFrameInterpolator>,
    render_size: [u32; 2],
    output_size: [u32; 2],
    mode: UpscaleMode,
    interpolate_enabled: bool,
}

impl MetalFxEngine {
    /// 创建初始 MetalFX 引擎（默认关闭超分和插帧）。
    pub(crate) fn new(render_size: [u32; 2], output_size: [u32; 2]) -> Self {
        Self {
            temporal: None,
            spatial: None,
            interpolator: None,
            render_size,
            output_size,
            mode: UpscaleMode::Off,
            interpolate_enabled: false,
        }
    }

    /// 同步配置并在需要时重建缩放器或插帧器。
    pub(crate) fn configure(
        &mut self,
        device: &ProtocolObject<dyn MTLDevice>,
        render_size: [u32; 2],
        output_size: [u32; 2],
        mode: UpscaleMode,
        interpolate_enabled: bool,
    ) -> Result<(), String> {
        let size_changed = self.render_size != render_size || self.output_size != output_size;
        let mode_changed = self.mode != mode;
        let interp_changed = self.interpolate_enabled != interpolate_enabled;
        self.render_size = render_size;
        self.output_size = output_size;
        self.mode = mode;
        self.interpolate_enabled = interpolate_enabled;

        if size_changed || mode_changed {
            self.temporal = None;
            self.spatial = None;
            match mode {
                UpscaleMode::Off => {}
                UpscaleMode::MetalFxTemporal => {
                    match NativeTemporalScaler::new(device, render_size, output_size) {
                        Ok(t) => self.temporal = Some(t),
                        Err(_) => {
                            // 缩放倍率超出时域允许区间时自动退回到空间超分。
                            self.spatial =
                                NativeSpatialScaler::new(device, render_size, output_size, true)
                                    .ok();
                        }
                    }
                }
                UpscaleMode::MetalFxSpatial => {
                    self.spatial =
                        NativeSpatialScaler::new(device, render_size, output_size, true).ok();
                }
            }
        }

        if size_changed || interp_changed {
            self.interpolator = None;
            if interpolate_enabled {
                let interp = NativeFrameInterpolator::new(device, render_size, output_size)?;
                self.interpolator = Some(interp);
            }
        }
        Ok(())
    }

    /// 当前是否处于活跃的时域超分（决定是否启用相机 Halton 抖动）。
    pub(crate) fn uses_temporal_jitter(&self) -> bool {
        self.mode == UpscaleMode::MetalFxTemporal && self.temporal.is_some()
    }

    /// 实际生效的超分模式。
    pub(crate) fn active_mode(&self) -> UpscaleMode {
        if self.temporal.is_some() {
            UpscaleMode::MetalFxTemporal
        } else if self.spatial.is_some() {
            UpscaleMode::MetalFxSpatial
        } else {
            UpscaleMode::Off
        }
    }

    /// 在同一条 `MTLCommandBuffer` 上编码超分；返回 `(是否已超分, 供后续使用的显示分辨率颜色纹理)`。
    pub(crate) fn encode_upscale<'a>(
        &self,
        cmd: &ProtocolObject<dyn MTLCommandBuffer>,
        targets: &'a Targets,
        step: &CameraStep,
    ) -> (bool, &'a ProtocolObject<dyn MTLTexture>) {
        if let Some(temporal) = &self.temporal {
            temporal.encode(
                cmd,
                &TemporalInputs {
                    color: &targets.scene_color,
                    depth: &targets.scene_depth,
                    motion: &targets.scene_motion,
                    reactive: &targets.scene_reactive,
                    output: &targets.upscaled_color,
                    jitter: [step.jitter.x, step.jitter.y],
                    reset: step.reset,
                },
            );
            return (true, &targets.upscaled_color);
        }
        if let Some(spatial) = &self.spatial {
            spatial.encode(cmd, &targets.scene_color, &targets.upscaled_color);
            return (true, &targets.upscaled_color);
        }
        (false, &targets.scene_color)
    }

    /// 若已启用插帧且存在上一帧颜色，则在同一条 `MTLCommandBuffer` 上编码 `MTLFXFrameInterpolator`。
    pub(crate) fn encode_interpolation(
        &self,
        cmd: &ProtocolObject<dyn MTLCommandBuffer>,
        targets: &Targets,
        current_display: &ProtocolObject<dyn MTLTexture>,
        step: &CameraStep,
        upscaled: bool,
    ) -> bool {
        let Some(interp) = &self.interpolator else {
            return false;
        };
        if !targets.has_prev_display {
            return false;
        }
        let jitter = if upscaled {
            [0.0, 0.0]
        } else {
            [step.jitter.x, step.jitter.y]
        };
        interp.encode(
            cmd,
            &InterpolateInputs {
                color: current_display,
                prev_color: &targets.prev_display_color,
                depth: &targets.scene_depth,
                motion: &targets.scene_motion,
                output: &targets.interp_output,
                delta_time: step.delta_time,
                near_plane: crate::targets::NEAR,
                far_plane: step.far,
                fov_deg: step.fovy_rad.to_degrees(),
                aspect_ratio: step.aspect,
                jitter,
                reset: step.reset,
            },
        );
        true
    }
}
