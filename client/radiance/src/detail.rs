//! 全局光照的开销参数。各档、各种机器按自己的余量调，不用重新编译着色器。

use crate::buffers::MOST_RAYS;

/// 算得多细。默认值给最高档用，往下减就能给更弱的显卡。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Detail {
    /// 每帧大约发多少条射线，和分辨率无关，最多 65535。越少越快，跟上变化也越慢。
    pub rays: u32,
    /// 一条射线最多走几步，到 256；一步是一格、一个 4×4×4 小块或一个空区块。
    pub steps: u32,
    /// 受光贴图比绘制尺寸缩小几倍，1 到 8。
    pub shrink: u32,
}

impl Detail {
    /// 超出范围的收回来。
    pub(crate) fn sane(self) -> Self {
        Self {
            rays: self.rays.clamp(1024, MOST_RAYS),
            steps: self.steps.clamp(1, 256),
            shrink: self.shrink.clamp(1, 8),
        }
    }
}

impl Default for Detail {
    fn default() -> Self {
        Self {
            rays: MOST_RAYS,
            steps: 96,
            shrink: 2,
        }
    }
}
