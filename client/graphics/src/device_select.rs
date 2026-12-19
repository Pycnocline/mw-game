//! 图形设备呈现模式、可选特性与多重间接绘制能力判定。
use wgpu::*;

/// 渲染初始化时向适配器按需申请的可选特性集。
pub(crate) const OPTIONAL_FEATURES: Features = crate::gpu_timer::FEATURES
    .union(Features::MULTI_DRAW_INDIRECT)
    .union(Features::INDIRECT_FIRST_INSTANCE);

/// Chooses a present mode. With sync on that is the automatic synchronised
/// mode; with it off, Immediate (lowest latency), then Mailbox, then whatever
/// automatic unsynchronised mode exists.
pub(crate) fn pick_mode(vsync: bool, supported: &[PresentMode]) -> PresentMode {
    if vsync {
        return PresentMode::AutoVsync;
    }
    [PresentMode::Immediate, PresentMode::Mailbox]
        .into_iter()
        .find(|m| supported.contains(m))
        .unwrap_or(PresentMode::AutoNoVsync)
}

/// 当前后端与特性是否允许启用多重间接索引绘制。
/// DX12 在 `wgpu-hal 24.0.4` 中 `draw_indexed_indirect` 硬编码 `first_instance = 0`，
/// 启用会破坏按 `instance_index` 取原点的着色器契约，因此 DX12 强制回退逐条 `draw_indexed`。
pub fn supports_mdi(backend: Backend, features: Features) -> bool {
    backend != Backend::Dx12
        && features.contains(Features::MULTI_DRAW_INDIRECT | Features::INDIRECT_FIRST_INSTANCE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsynchronised_prefers_immediate_then_mailbox() {
        let all = [
            PresentMode::Fifo,
            PresentMode::Mailbox,
            PresentMode::Immediate,
        ];
        assert_eq!(pick_mode(false, &all), PresentMode::Immediate);
        assert_eq!(pick_mode(false, &all[..2]), PresentMode::Mailbox);
        assert_eq!(pick_mode(false, &all[..1]), PresentMode::AutoNoVsync);
        assert_eq!(pick_mode(true, &all), PresentMode::AutoVsync);
    }

    #[test]
    fn mdi_disabled_on_dx12_and_when_features_missing() {
        let both = Features::MULTI_DRAW_INDIRECT | Features::INDIRECT_FIRST_INSTANCE;
        assert!(supports_mdi(Backend::Vulkan, both));
        assert!(supports_mdi(Backend::Metal, both));
        assert!(!supports_mdi(Backend::Dx12, both));
        assert!(!supports_mdi(
            Backend::Vulkan,
            Features::MULTI_DRAW_INDIRECT
        ));
        assert!(!supports_mdi(Backend::Vulkan, Features::empty()));
    }
}
