//! 图形设备呈现模式、可选特性与多重间接绘制能力判定。
use wgpu::*;

/// 渲染初始化时向适配器按需申请的可选特性集。
pub(crate) const OPTIONAL_FEATURES: Features = crate::gpu_timer::FEATURES
    .union(Features::TIMESTAMP_QUERY_INSIDE_PASSES)
    .union(Features::PIPELINE_STATISTICS_QUERY)
    .union(Features::INDIRECT_FIRST_INSTANCE)
    .union(Features::DUAL_SOURCE_BLENDING);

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

/// 固定条数的间接多绘需要间接执行能力。区块原点还依赖非零起始实例号。
/// DX12 由间接校验通道写入根常量，缺少校验通道的前置能力时走逐条绘制。
pub(crate) fn supports_mdi(
    features: Features,
    flags: DownlevelFlags,
    storage_slots: u32,
    disable: bool,
) -> bool {
    !disable
        && features.contains(Features::INDIRECT_FIRST_INSTANCE)
        && flags.contains(DownlevelFlags::INDIRECT_EXECUTION | DownlevelFlags::COMPUTE_SHADERS)
        && storage_slots >= 2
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
    fn mdi_requires_first_instance_and_indirect_validation() {
        let first = Features::INDIRECT_FIRST_INSTANCE;
        let indirect = DownlevelFlags::INDIRECT_EXECUTION;
        let compute = DownlevelFlags::COMPUTE_SHADERS;
        let both = indirect | compute;
        assert!(supports_mdi(first, both, 2, false));
        assert!(!supports_mdi(Features::empty(), both, 2, false));
        assert!(!supports_mdi(first, indirect, 2, false));
        assert!(!supports_mdi(first, compute, 2, false));
        assert!(!supports_mdi(first, both, 1, false));
        assert!(!supports_mdi(first, both, 2, true));
    }
}
