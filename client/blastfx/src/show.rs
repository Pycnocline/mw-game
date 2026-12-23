//! [`crate::Stage`] 交给显卡那边的东西。
use bytemuck::{Pod, Zeroable};
use glam::{IVec3, Vec3};
use std::sync::{Arc, Mutex};

/// 熏黑的地方最多几处，着色器里的数组也是这么大。
pub const BURSTS: usize = 32;
/// 引信最多画几根。
pub const FUSES: usize = 4;
/// 火星最多几粒。
pub const SPARKS: usize = 2048;
/// 一次最多注入几处。
pub const SOURCES: usize = 64;
/// 刚炸开、体素网格还没跟上的洞最多几个。
pub const HOLES: usize = 8;

/// 场原地不动时的搬法：不平移，一倍。
pub const SAME: [f32; 4] = [0., 0., 0., 1.];

/// 要注入场里的一处，和着色器的 `Source` 一致。
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Source {
    /// 从场的最小角量起的位置和半径，单位格子。
    pub at: [f32; 4],
    /// 种类、胀速或尘量、推多快、随机的转角。
    pub how: [f32; 4],
}

/// 推演一步要的数，和着色器的 `Step` 一致。
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Step {
    pub corner: [i32; 4],
    pub main: [f32; 4],
    pub wind: [f32; 4],
    pub rates: [f32; 4],
    pub more: [f32; 4],
    /// 指向太阳，画的时候按渲染器的填。
    pub sun: [f32; 4],
    pub remap: [f32; 4],
    pub holes: [[f32; 4]; HOLES],
}

/// 一粒火星。
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Spark {
    pub at: [f32; 3],
    pub half: f32,
    /// 显示空间的颜色和亮度。
    pub color: [f32; 4],
}

/// 还没算的推演。画面取走就清空，免得同一份算两遍。
#[derive(Clone, Debug, Default)]
pub struct Work {
    pub step: Option<Step>,
    pub steps: u32,
    /// 场要从零开始。
    pub fresh: bool,
    /// 要不要过一遍注入：有新的爆炸，或换了格子大小。
    pub seed: bool,
    pub sources: Vec<Source>,
}

impl Work {
    /// 前一份还没算，接在这一份前面。
    fn after(&mut self, left: Self) {
        let Some(old) = left.step else { return };
        self.fresh = left.fresh;
        self.steps = (self.steps + left.steps).min(crate::stage::MOST_STEPS);
        let step = self.step.get_or_insert(old);
        if !left.seed {
            return;
        }
        // 这一份又换了格子大小时，旧的注入位置对不上了，只留新的。
        if step.remap == SAME {
            step.remap = old.remap;
            self.sources.splice(0..0, left.sources);
            self.sources.truncate(SOURCES);
            step.main[2] = self.sources.len() as f32;
        }
        self.seed = true;
    }
}

/// 一帧要画的东西。位置都从 `base` 量起，离世界原点再远也准。
#[derive(Clone, Debug, Default)]
pub struct Show {
    pub(crate) base: IVec3,
    /// 场的最小角和格子边长。
    pub(crate) corner: Vec3,
    pub(crate) cell: f32,
    /// 场里还有没有烟火。
    pub(crate) smoky: bool,
    pub(crate) time: f32,
    pub(crate) flash: f32,
    /// 炸过的地方，w 是半径。
    pub(crate) bursts: Vec<([f32; 4], f32)>,
    /// 炸药方块的最小角，w 是引信烧到几成。
    pub(crate) fuses: Vec<[f32; 4]>,
    pub(crate) sparks: Vec<Spark>,
    pub(crate) work: Work,
}

impl Show {
    /// 这一帧有没有要画的。
    pub fn any(&self) -> bool {
        self.smoky || !self.bursts.is_empty() || !self.fuses.is_empty() || !self.sparks.is_empty()
    }
}

/// 两边共用的一份。
#[derive(Clone, Debug, Default)]
pub struct Shared(Arc<Mutex<Show>>);

impl Shared {
    /// 换上新的一帧。上一帧还没算的推演接着算，不会丢。
    pub fn put(&self, mut next: Show) {
        let mut now = self.lock();
        let left = std::mem::take(&mut now.work);
        // 重新开始的场用不着旧的。
        if !next.work.fresh {
            next.work.after(left);
        }
        *now = next;
    }

    /// 取走这一帧，推演只交出去一次。
    pub(crate) fn take(&self) -> Show {
        let mut now = self.lock();
        let work = std::mem::take(&mut now.work);
        Show {
            work,
            ..now.clone()
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Show> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}
