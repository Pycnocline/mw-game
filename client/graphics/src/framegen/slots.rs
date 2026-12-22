//! 生成帧使用的双槽离屏贴图组：一份不含界面的真实帧，外加两份轮换呈现的真实/生成帧。
use crate::pipeline::Output;
use crate::targets::Image;
use wgpu::*;

/// 轮流使用的画面份数：一份正在录制，一份在呈现线程手里。
pub(super) const SLOTS: usize = 2;

/// 一份待送出的画面，都已叠好界面。
pub(super) struct Slot {
    pub real: Image,
    pub extra: Image,
}

pub(super) struct Images {
    pub size: [u32; 2],
    /// 不含界面的真实帧。
    pub clean: Image,
    pub slots: Vec<Slot>,
}

impl Images {
    pub(super) fn new(device: &Device, size: [u32; 2], format: TextureFormat) -> Self {
        let output = Output { format, samples: 1 };
        let base = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_SRC;
        let can_store = format != TextureFormat::Bgra8Unorm
            || device.features().contains(Features::BGRA8UNORM_STORAGE);
        let extra_usage = base
            | TextureUsages::COPY_DST
            | if can_store {
                TextureUsages::STORAGE_BINDING
            } else {
                TextureUsages::empty()
            };
        let make = |label, usage| Image::with(device, label, size, output, usage);
        Self {
            size,
            clean: make("frame without hud", base),
            slots: (0..SLOTS)
                .map(|_| Slot {
                    real: make("real frame", base),
                    extra: make("generated frame", extra_usage),
                })
                .collect(),
        }
    }
}
