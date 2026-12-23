//! 实用方块后期组规则（组 `tools-utility-blocks-later`）：保险箱、门铃、液位显示板、
//! 疗养垫、升降台、滑翔翼、海绵、弹跳垫。
//!
//! 纯逻辑、整数运算、只依赖游戏时间（刻数由调用方传入）。说明列没有给出的数值（脉冲长度、
//! 疗养速率、海绵吸水量等）一律由调用方传入，缺口见分片 README 的“待设计”。

use mw_coord::{coord, Coord};

/// 保险箱的格数。
pub const SAFE_SLOTS: usize = 27;
/// 升降台两块之间允许的最大相隔格数。
pub const LIFT_MAX_SPAN: i32 = 32;
/// 滑翔翼下落速度，毫格每秒（每秒 2 格）。
pub const GLIDER_FALL_MILLI_PER_SEC: u64 = 2_000;
/// 滑翔翼水平速度，毫格每秒（每秒 8 格）。
pub const GLIDER_FORWARD_MILLI_PER_SEC: u64 = 8_000;
/// 海绵吸水半径，单位为格。
pub const SPONGE_RADIUS: i32 = 4;
/// 弹跳垫弹起的高度，单位为格。
pub const BOUNCE_RISE: u32 = 6;

/// 保险箱的自动化开关，三档。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Automation {
    /// 只进：管道与设备只能放入。
    InOnly,
    /// 只出：管道与设备只能取出。
    OutOnly,
    /// 禁自动化：管道与设备既不能放入也不能取出。
    Off,
}

/// 保险箱的归属与自动化设置（27 格内容由背包模块的容器保存）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Safe {
    owner: u64,
    team: Vec<u64>,
    /// 当前自动化档位。
    pub automation: Automation,
}

impl Safe {
    /// 新保险箱：归 `owner` 所有，`team` 为队伍成员，默认禁自动化。
    pub fn new(owner: u64, team: Vec<u64>) -> Self {
        Safe {
            owner,
            team,
            automation: Automation::Off,
        }
    }

    /// 玩家能否打开：所有者与队伍成员可开。
    pub fn can_open(&self, player: u64) -> bool {
        player == self.owner || self.team.contains(&player)
    }

    /// 只有所有者能改自动化档位；返回是否生效。
    pub fn set_automation(&mut self, player: u64, mode: Automation) -> bool {
        let ok = player == self.owner;
        if ok {
            self.automation = mode;
        }
        ok
    }

    /// 自动化设备能否放入。
    pub fn automation_may_insert(&self) -> bool {
        self.automation == Automation::InOnly
    }

    /// 自动化设备能否取出。
    pub fn automation_may_extract(&self) -> bool {
        self.automation == Automation::OutOnly
    }
}

/// 门铃：按一下发出声响并输出短脉冲。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeskBell {
    pulse_until: u64,
}

impl DeskBell {
    /// 在 `now` 刻按下，脉冲持续 `pulse` 刻（长度说明列没给，由调用方传入）；返回是否发声。
    /// 脉冲未结束时再按只续不重发声。
    pub fn press(&mut self, now: u64, pulse: u64) -> bool {
        let sounds = !self.output(now);
        self.pulse_until = now + pulse;
        sounds
    }

    /// 此刻是否在输出脉冲。
    pub fn output(&self, now: u64) -> bool {
        now < self.pulse_until
    }
}

/// 相邻罐的流向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    /// 存量在增加。
    In,
    /// 存量在减少。
    Out,
    /// 存量不变。
    Still,
}

/// 液位显示板的读数（只读，不改罐）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gauge {
    /// 存量。
    pub amount: u64,
    /// 容量。
    pub capacity: u64,
    /// 存量占容量的整数百分比（向下取整，容量为 0 时为 0）。
    pub percent: u64,
    /// 与上次读数相比的流向。
    pub flow: Flow,
}

/// 读相邻罐：`previous` 为上一次读到的存量。
pub fn read_gauge(amount: u64, capacity: u64, previous: u64) -> Gauge {
    Gauge {
        amount,
        capacity,
        percent: (amount * 100).checked_div(capacity).unwrap_or(0),
        flow: match amount.cmp(&previous) {
            std::cmp::Ordering::Greater => Flow::In,
            std::cmp::Ordering::Less => Flow::Out,
            std::cmp::Ordering::Equal => Flow::Still,
        },
    }
}

/// 疗养垫：站上去按电量缓慢恢复血量，被攻击即中断（需离开再站上才重新开始）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HealPad {
    interrupted: bool,
}

impl HealPad {
    /// 玩家被攻击：本次站立的恢复中断。不改战斗数值。
    pub fn attacked(&mut self) {
        self.interrupted = true;
    }

    /// 推进一刻：`standing` 为玩家是否站在垫上，`power` 为可用电量，每刻恢复 `heal` 点血、耗 `cost` 电
    /// （速率说明列没给，由调用方传入）。返回 (新血量, 实际耗电)；血满、断电、中断或没站上时不恢复。
    pub fn tick(
        &mut self,
        standing: bool,
        power: u64,
        hp: u32,
        max_hp: u32,
        heal: u32,
        cost: u64,
    ) -> (u32, u64) {
        if !standing {
            self.interrupted = false;
            return (hp, 0);
        }
        if self.interrupted || hp >= max_hp || power < cost {
            return (hp, 0);
        }
        ((hp + heal).min(max_hp), cost)
    }
}

/// 升降方向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lift {
    /// 跳跃上行。
    Up,
    /// 潜行下行。
    Down,
}

/// 同一纵列里升降台的高度 `pads` 中，从 `from` 高度出发按方向到达哪一块：
/// 取该方向上最近的一块，相隔不超过 [`LIFT_MAX_SPAN`] 格，瞬间到达；没有则 `None`。
pub fn lift_target(pads: &[Coord], from: Coord, dir: Lift) -> Option<Coord> {
    let near = pads.iter().copied().filter(|&y| match dir {
        Lift::Up => y > from,
        Lift::Down => y < from,
    });
    let best = match dir {
        Lift::Up => near.min(),
        Lift::Down => near.max(),
    }?;
    ((best - from).abs() <= coord(LIFT_MAX_SPAN)).then_some(best)
}

/// 滑翔翼是否展开：手持且离地（在空中）。
pub fn glider_deployed(held: bool, airborne: bool) -> bool {
    held && airborne
}

/// 展开后经过 `ticks` 刻（每秒 `ticks_per_second` 刻）移动的距离，单位毫格：(水平, 下落)。
pub fn glider_travel(ticks: u64, ticks_per_second: u64) -> (u64, u64) {
    let tps = ticks_per_second.max(1);
    (
        GLIDER_FORWARD_MILLI_PER_SEC * ticks / tps,
        GLIDER_FALL_MILLI_PER_SEC * ticks / tps,
    )
}

/// 海绵放下后的吸水结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Soak {
    /// 被吸走的水源块位置，由近到远，同距按 (y, x, z) 排序。
    pub taken: Vec<(Coord, Coord, Coord)>,
    /// 是否吸满，变成湿海绵。
    pub wet: bool,
}

/// 海绵在 `at` 放下：吸走半径 [`SPONGE_RADIUS`] 格（欧氏距离）内的水源块，最多 `capacity` 块
/// （吸满量说明列没给，由调用方传入）；吸满即变湿海绵，需在熔炉里烘干复用。
pub fn sponge_soak(
    at: (Coord, Coord, Coord),
    water: &[(Coord, Coord, Coord)],
    capacity: usize,
) -> Soak {
    let dist = |p: &(Coord, Coord, Coord)| mw_coord::dist_sq([p.0, p.1, p.2], [at.0, at.1, at.2]);
    let mut near: Vec<_> = water
        .iter()
        .copied()
        .filter(|p| dist(p) <= i64::from(SPONGE_RADIUS * SPONGE_RADIUS))
        .collect();
    near.sort_by_key(|p| (dist(p), p.1, p.0, p.2));
    near.dedup();
    near.truncate(capacity);
    Soak {
        wet: capacity > 0 && near.len() == capacity,
        taken: near,
    }
}

/// 落在弹跳垫上的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounce {
    /// 弹起高度，单位为格。
    pub rise: u32,
    /// 坠落伤害是否被免除。
    pub fall_damage_free: bool,
    /// 水平速度是否保持不变。
    pub keeps_horizontal_speed: bool,
}

/// 落到弹跳垫：潜行时穿过（不弹，返回 `None`），否则免坠落伤害并弹起 [`BOUNCE_RISE`] 格。
pub fn bounce_land(sneaking: bool) -> Option<Bounce> {
    (!sneaking).then_some(Bounce {
        rise: BOUNCE_RISE,
        fall_damage_free: true,
        keeps_horizontal_speed: true,
    })
}
