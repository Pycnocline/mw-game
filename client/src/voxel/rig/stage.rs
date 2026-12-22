//! 造型评审用的拍摄场景：摆哪些机器、搭什么景、镜头怎么走。坐标相对搭景的西北角地面。

use super::Look;
use serde::Deserialize;

/// 一场拍摄。
#[derive(Clone, Debug, Deserialize)]
pub struct Scene {
    /// 造型文件，相对场景文件。
    pub rigs: String,
    pub size: [u32; 2],
    pub hours: f32,
    /// 搭景比原地面高出几格，落在水上时用。
    #[serde(default)]
    pub lift: i32,
    /// 搭景：方块名与起止格，`air` 为空。
    pub fills: Vec<(String, [i32; 3], [i32; 3])>,
    pub machines: Vec<Machine>,
    /// 景里作比例的人：镜头开始时的脚底位置、朝向（弧度）、每秒向前走几格。
    #[serde(default)]
    pub people: Vec<([f32; 3], f32, f32)>,
    pub shots: Vec<Shot>,
}

/// 摆在景里的一台。
#[derive(Clone, Debug, Deserialize)]
pub struct Machine {
    pub rig: String,
    pub at: [i32; 3],
    #[serde(default)]
    pub turns: u8,
    #[serde(default)]
    pub look: Look,
    /// 错开相位，秒。
    #[serde(default)]
    pub offset: f32,
    /// 机身的方块光和天光，0 到 15；不写就取机顶那一格的。
    pub light: Option<[u8; 2]>,
}

/// 一个镜头。
#[derive(Clone, Debug, Deserialize)]
pub struct Shot {
    pub name: String,
    pub eye: [f32; 3],
    pub target: [f32; 3],
    pub fov: f32,
    /// 起始时刻，秒。
    #[serde(default)]
    pub from: f32,
    /// 一共几帧，帧率 `fps`；一帧就是一张图。
    #[serde(default = "one")]
    pub frames: u32,
    #[serde(default = "thirty")]
    pub fps: f32,
    /// 拍摄中镜头移动到的位置。
    pub eye_to: Option<[f32; 3]>,
    pub target_to: Option<[f32; 3]>,
}

fn one() -> u32 {
    1
}

fn thirty() -> f32 {
    30.
}

impl Scene {
    /// 读一份场景文件。
    pub fn parse(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|e| format!("拍摄场景：{e}"))
    }
}
