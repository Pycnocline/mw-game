//! 每处景观的固定机位、时刻和天气。截图与实机验收都从这里取，不各写一份。

use super::{Heading, Vista, VISTA_SEA};

/// 一个固定机位。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// 眼睛的世界坐标。
    pub eye: [f32; 3],
    /// 偏航与俯仰，度；偏航 0 朝北，向东增大，俯仰向上为正。
    pub yaw: f32,
    pub pitch: f32,
    /// 一天中的时刻，小时。
    pub hours: f32,
    /// 天气短名：`clear`、`rain`。
    pub weather: &'static str,
    /// 只要雨天的云，不画雨丝。
    pub dry: bool,
    /// 这一天的天色：尘、积云、高云各有多少，0..=1，含义见客户端的 `Mood`。
    pub mood: [f32; 3],
    /// 月相：0 新月，0.5 满月。
    pub moon: f32,
    /// 云从世界开始飘了多少秒，决定头顶是哪一片云。
    pub clouds: f64,
    /// 看全这处景观需要的水平和竖直视距，区块数。
    pub chunks: (i32, i32),
}

impl Vista {
    /// 验收用的机位。
    pub fn view(self) -> View {
        // 眼睛离地高度、偏右多少度、俯仰、时刻、天气、视距。
        let (lift, right, pitch, hours, weather, chunks) = match self {
            Vista::LampRoom => (0.6, 0., 13., 18.36, "clear", (20, 3)),
            Vista::LanternPond => (0., 8., -2., 16.6, "rain", (12, 3)),
            Vista::GoldenVillage => (1.62, 3., 6., 17.6, "clear", (32, 6)),
            Vista::RedHeadland => (1.62, 6., -3., 17.5, "clear", (24, 4)),
            Vista::RainValley => (1.62, 6., 3., 15.6, "rain", (32, 4)),
            Vista::DawnMeadow => (1.62, 20., 1., 17.2, "rain", (20, 3)),
            Vista::MistyRiver => (1.62, 14., -9., 8.2, "clear", (24, 4)),
            Vista::MoonCove => (1.62, -38., 0., 19.5, "clear", (24, 4)),
        };
        let floor = match self {
            Vista::LanternPond => VISTA_SEA as f32 + 2.9,
            _ => self.ground(0, 0) as f32 + 1.,
        };
        let mood = match self {
            Vista::RedHeadland => [1., 0.35, 0.9],
            Vista::LampRoom => [0., 0.1, 0.1],
            // 高处的薄云多一些，有几缕从月亮旁边过。
            Vista::MoonCove => [0., 0.15, 0.45],
            _ => [0., 0.5, 0.5],
        };
        // 灯塘往前走到池沿跟前（朝西是 x 减小），从高一点的地方看，薄水映得出灯和花。
        let ahead = match self {
            Vista::LanternPond => 8.,
            _ => 0.,
        };
        View {
            eye: [0.5 - ahead, floor + lift, 0.5],
            yaw: right
                + match self.heading() {
                    Heading::East => 90.,
                    Heading::South => 180.,
                    Heading::West => -90.,
                },
            pitch,
            hours,
            weather,
            dry: matches!(self, Vista::LanternPond | Vista::DawnMeadow),
            mood,
            moon: if self == Vista::MoonCove { 0.16 } else { 0.5 },
            // 各挑一片云。红色海岬：太阳整个露出来，左上有一团厚云。灯笼池塘：太阳正从云缝里露出来。雨谷：光柱朝两边散开，草坡一半在云影里。
            clouds: match self {
                Vista::LanternPond => 2100.,
                Vista::RainValley => 1830.,
                Vista::MoonCove => 300.,
                Vista::RedHeadland => 3000.,
                _ => 0.,
            },
            chunks,
        }
    }
}
