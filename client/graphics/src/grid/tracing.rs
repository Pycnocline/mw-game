//! 倒影和灯光遮挡在体素网格里步进的参数。各档、各种机器按自己的余量调，不用重新编译着色器。

/// 只走一条不散开的射线时，最粗糙到多少还像样。
const SHARP: f32 = 0.34;

/// 一条倒影射线走多少步、多远，多粗糙的面才走。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tracing {
    /// 最多走几步；一步是一格、一个 4×4×4 小块或一个空区块。0 表示不走。
    pub steps: u32,
    /// 最远多少格。网格以相机为中心，水平只有 128 格，再远也找不到东西。
    pub reach: f32,
    /// 粗糙度超过它的面不走，0 到 1。
    pub rough: f32,
    /// 粗糙的面每个像素走几条，1 到 8。越多越干净也越慢；镜面只走一条。
    pub rays: u32,
    /// 没有阴影图的灯，每个像素最多给几盏查遮挡，0 到 4。0 时它们只有方块光。
    pub lamps: u32,
}

impl Tracing {
    /// 不走射线。
    pub const OFF: Self = Self {
        steps: 0,
        reach: 0.,
        rough: 0.,
        rays: 1,
        lamps: 0,
    };

    /// [`Self::packed`] 的字节数。
    pub(crate) const BYTES: u64 = 32;

    /// 着色器里 `tracing` 的内容。`turn` 是这一帧用第几组方向；
    /// 没有时域累积时为 `None`，射线不散开，粗糙的面也就不走，免得映出过分清楚的边。
    pub(crate) fn packed(self, turn: Option<u32>) -> [f32; 8] {
        let rough = match turn {
            Some(_) => self.rough,
            None => self.rough.min(SHARP),
        };
        [
            self.steps as f32,
            self.reach,
            rough,
            turn.unwrap_or(0) as f32,
            if turn.is_some() {
                self.rays.clamp(1, 8) as f32
            } else {
                1.
            },
            self.lamps.min(4) as f32,
            0.,
            0.,
        ]
    }
}

impl Default for Tracing {
    fn default() -> Self {
        Self {
            steps: 96,
            reach: 112.,
            rough: 0.6,
            rays: 2,
            lamps: 3,
        }
    }
}
