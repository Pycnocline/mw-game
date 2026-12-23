//! 载具的一格：质量、耐撞程度和它提供的力。
//!
//! 单位：长度一格，时间一秒，质量以“一格水”为 1。

/// 格坐标，载具自己的静止格子。前方是 -z，右方是 +x，上方是 +y。
pub type Cell3 = [i32; 3];

/// 六个朝向，顺序与 [`DIRS`] 一致。
pub const DIRS: [Cell3; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// 一格除了重量之外还做什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// 普通方块，只有重量和外形。
    Block,
    /// 车轮，带悬挂。在质心前方的轮子会转向。
    Wheel,
    /// 发动机，给车轮和螺旋桨供力。
    Engine,
    /// 电动机，和发动机一样出力，但要供电，见 [`crate::World::energize`]。
    Motor,
    /// 螺旋桨，推力沿 [`DIRS`] 的这个方向。
    Propeller(u8),
    /// 水平翼面，产生升力；靠外的随滚转偏，靠后的随俯仰偏。
    Wing,
    /// 竖直舵面，随转向偏。在水里也有用。
    Fin,
    /// 气囊布。布围住的密闭空间是气室。
    Envelope,
    /// 加热器。有它气室才有升力。
    Burner,
    /// 陀螺仪，把机身往水平方向扶。
    Gyro,
}

/// 载具里的一格。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    /// 质量。
    pub mass: f32,
    /// 单个接触点一步内受到多大冲量才碎。
    pub toughness: f32,
    /// 是否参与碰撞并挡水。
    pub solid: bool,
    /// 部件。
    pub part: Part,
}

impl Cell {
    /// 只有重量和外形的方块。
    #[must_use]
    pub const fn block(mass: f32, toughness: f32) -> Self {
        Self::part(mass, toughness, Part::Block)
    }

    /// 带功能的方块。车轮不参与方块碰撞，由悬挂接触地面。
    #[must_use]
    pub const fn part(mass: f32, toughness: f32, part: Part) -> Self {
        Self {
            mass,
            toughness,
            solid: !matches!(part, Part::Wheel | Part::Propeller(_)),
            part,
        }
    }
}
