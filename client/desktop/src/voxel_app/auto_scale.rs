//! “自动”渲染比例：显卡吃力时按每边三分之二绘制，靠超分补回细节。
//!
//! 超分自己也要时间，画得本来就快时降比例反而更慢，所以高档看实测的显卡耗时再决定；
//! 最高档在 4K 上一定划算，直接降。

use mw_graphics::voxel::pack::Tier;

/// 窗口像素多过它（介于 2K 和 4K 之间），最高档一开始就降。
const MANY_PIXELS: u64 = 6_000_000;
/// 一帧的显卡耗时超过这么多毫秒算吃力，大约是跑不到 80 帧。
const SLOW_MS: f32 = 12.;
/// 吃力的帧比不吃力的多出这么多才降，读档和转头时的几下卡顿不算。
const PATIENCE: u32 = 240;

/// 现在取多少，以及攒下的判断依据。
#[derive(Default)]
pub(super) struct AutoScale {
    /// 判断是对哪个窗口尺寸和档位做的，换了就重来。
    shown: Option<([u32; 2], Tier)>,
    slow: u32,
    lowered: bool,
}

impl AutoScale {
    /// 窗口尺寸或档位可能变了。返回该用的比例，百分比。`upscaling` 是超分能不能用。
    pub fn choose(&mut self, size: [u32; 2], tier: Tier, upscaling: bool) -> u8 {
        if self.shown != Some((size, tier)) {
            let many = size.map(u64::from).iter().product::<u64>() > MANY_PIXELS;
            *self = Self {
                shown: Some((size, tier)),
                slow: 0,
                lowered: many && tier == Tier::Top,
            };
        }
        // macOS 的超分还没有真机验证，不降。
        if self.lowered && upscaling && !cfg!(target_os = "macos") {
            67
        } else {
            100
        }
    }

    /// 记一帧的显卡耗时。返回真表示刚决定要降。降了就不再升回去，
    /// 免得降完变快、升回又变慢，来回跳；换窗口尺寸或档位时重新判断。
    pub fn observe(&mut self, gpu_ms: f32) -> bool {
        let heavy = matches!(self.shown, Some((_, Tier::High | Tier::Top)));
        if self.lowered || !heavy {
            return false;
        }
        if gpu_ms > SLOW_MS {
            self.slow += 1;
        } else {
            self.slow = self.slow.saturating_sub(1);
        }
        self.lowered = self.slow >= PATIENCE;
        self.lowered
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOW: u8 = if cfg!(target_os = "macos") { 100 } else { 67 };
    const UHD: [u32; 2] = [3840, 2160];
    const HD: [u32; 2] = [1920, 1080];

    /// 连着这么多帧都是 `ms`，中途有没有决定要降。
    fn run(auto: &mut AutoScale, frames: u32, ms: f32) -> bool {
        (0..frames).any(|_| auto.observe(ms))
    }

    #[test]
    fn the_top_tier_starts_lowered_on_many_pixels_only() {
        let mut auto = AutoScale::default();
        assert_eq!(auto.choose(UHD, Tier::Top, true), LOW);
        assert_eq!(auto.choose(UHD, Tier::Top, false), 100, "超分用不了");
        assert_eq!(auto.choose(HD, Tier::Top, true), 100);
        assert_eq!(auto.choose(UHD, Tier::High, true), 100);
    }

    #[test]
    fn a_slow_card_lowers_and_stays_lowered_until_the_window_changes() {
        let mut auto = AutoScale::default();
        auto.choose(HD, Tier::High, true);
        assert!(!run(&mut auto, PATIENCE * 2, 3.), "快的显卡不用降");
        assert!(!run(&mut auto, PATIENCE / 2, 40.), "一阵卡顿不算");
        assert!(run(&mut auto, PATIENCE, 20.));
        assert_eq!(auto.choose(HD, Tier::High, true), LOW);
        assert!(!run(&mut auto, PATIENCE * 2, 8.));
        assert_eq!(auto.choose(HD, Tier::High, true), LOW);
        assert_eq!(auto.choose([1280, 720], Tier::High, true), 100);
    }

    #[test]
    fn light_tiers_never_lower() {
        let mut auto = AutoScale::default();
        auto.choose(UHD, Tier::Low, true);
        assert!(!run(&mut auto, PATIENCE * 2, 40.));
    }
}
