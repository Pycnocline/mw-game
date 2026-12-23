//! 电路方块的种类，以及它和方块全名的对应。
//!
//! 名字由三段组成：本体与设置、外观后缀（`_on`、`_busy`）、朝向后缀（`:east` 等，朝北省略）。

use crate::sensor::Sensor;
use crate::tone::Tone;
use mw_sandbox::doors::{
    WOODEN_DOOR_LOWER_CLOSED, WOODEN_DOOR_LOWER_OPEN, WOODEN_DOOR_UPPER_CLOSED,
    WOODEN_DOOR_UPPER_OPEN,
};
use mw_signal::{Dir, Op, Part, MAX_LEVEL};

/// 信号线的颜色，不同色互不相连。第一种不带后缀。
pub const COLORS: [&str; 4] = ["", "_blue", "_green", "_yellow"];

/// 自己不换外观、只等信号的方块。它们收到信号时出现在 [`crate::Output::signals`] 里，由各自的宿主处理。
/// 新的受控方块在这里加一行即可，没登记的名字不起作用。
pub const RECEIVERS: [&str; 8] = [
    "base:tnt",
    "base:hopper",
    "base:hopper_east",
    "base:hopper_south",
    "base:hopper_west",
    "base:hopper_floor",
    "base:crafter",
    "base:alarm_siren",
];

const DOORS: [(&str, bool, bool); 4] = [
    (WOODEN_DOOR_LOWER_CLOSED, false, false),
    (WOODEN_DOOR_UPPER_CLOSED, true, false),
    (WOODEN_DOOR_LOWER_OPEN, false, true),
    (WOODEN_DOOR_UPPER_OPEN, true, true),
];
const FACINGS: [&str; 4] = ["", ":east", ":south", ":west"];
const LOOKS: [(Look, &str); 3] = [(Look::Off, ""), (Look::On, "_on"), (Look::Busy, "_busy")];

/// 灯与元件的外观。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Look {
    /// 没有信号。
    Off,
    /// 有信号。
    On,
    /// 正在快速翻转：固定显示半亮，不再逐次更换。
    Busy,
}

/// 手动信号源。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Switch {
    /// 拉杆：右键换挡。
    Lever,
    /// 按钮：按下后保持 [`crate::BUTTON_STEPS`] 步。
    Button,
    /// 压力板：有人踩着时送出信号。
    Plate,
}

impl Switch {
    const ALL: [(Self, &'static str); 3] = [
        (Self::Lever, "lever"),
        (Self::Button, "button"),
        (Self::Plate, "pressure_plate_wood"),
    ];
}

/// 逻辑与延时元件，连同它的设置。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Gate {
    /// 反相。
    Inverter,
    /// 延时，步数为 1、2、4 或 8。
    Delay(u8),
    /// 与。
    And,
    /// 异或。
    Xor,
    /// 比较。
    Compare,
    /// 相减。
    Subtract,
    /// 锁存。
    Latch,
    /// 引脚：平时延时一步，框选封装时是芯片的一只脚。
    Pin,
}

impl Gate {
    /// 全部元件与设置，以及对应的方块短名。
    pub(crate) const ALL: [(Self, &'static str); 11] = [
        (Self::Inverter, "signal_inverter"),
        (Self::Delay(1), "signal_delay"),
        (Self::Delay(2), "signal_delay_2"),
        (Self::Delay(4), "signal_delay_4"),
        (Self::Delay(8), "signal_delay_8"),
        (Self::And, "signal_gate"),
        (Self::Xor, "signal_gate_xor"),
        (Self::Compare, "signal_compare"),
        (Self::Subtract, "signal_compare_subtract"),
        (Self::Latch, "signal_latch"),
        (Self::Pin, "signal_pin"),
    ];

    /// 右键换到的下一种设置，没有设置的元件返回 `None`。
    fn cycled(self) -> Option<Self> {
        Some(match self {
            Self::Delay(1) => Self::Delay(2),
            Self::Delay(2) => Self::Delay(4),
            Self::Delay(4) => Self::Delay(8),
            Self::Delay(_) => Self::Delay(1),
            Self::And => Self::Xor,
            Self::Xor => Self::And,
            Self::Compare => Self::Subtract,
            Self::Subtract => Self::Compare,
            Self::Inverter | Self::Latch | Self::Pin => return None,
        })
    }

    fn op(self) -> (Op, u8) {
        match self {
            Self::Inverter => (Op::Not, 1),
            Self::Delay(n) => (Op::Pass, n),
            Self::And => (Op::And, 1),
            Self::Xor => (Op::Xor, 1),
            Self::Compare => (Op::Compare, 1),
            Self::Subtract => (Op::Subtract, 1),
            Self::Latch => (Op::Latch, 1),
            Self::Pin => (Op::Pass, 1),
        }
    }
}

/// 一格电路方块。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Piece {
    /// 信号线，内容是 [`COLORS`] 的下标。
    Wire(u8),
    /// 手动信号源与它是否正送出信号。
    Switch(Switch, bool),
    /// 传感器与它的设置。
    Sensor(Sensor),
    /// 信号灯。
    Lamp(Look),
    /// 三色指示灯。
    Indicator(Tone),
    /// 元件、外观与朝向（0 北、1 东、2 南、3 西，指方块正面，正面朝玩家，信号从背面送出）。
    Gate(Gate, Look, u8),
    /// 木门的一格。
    Door {
        /// 是不是上半格。
        upper: bool,
        /// 是否开着。
        open: bool,
    },
    /// [`RECEIVERS`] 里的方块，内容是下标。
    Receiver(u8),
    /// 芯片。
    Chip {
        /// 装着图纸。
        set: bool,
        /// 正面朝向，同元件。
        front: u8,
    },
}

impl Piece {
    /// 全部种类，顺序固定。
    pub fn all() -> impl Iterator<Item = Self> {
        let wires = (0..COLORS.len() as u8).map(Self::Wire);
        let switches = Switch::ALL
            .iter()
            .flat_map(|&(s, _)| [false, true].map(|on| Self::Switch(s, on)));
        let lamps = LOOKS.iter().map(|&(l, _)| Self::Lamp(l));
        let gates = Gate::ALL.iter().flat_map(|&(g, _)| {
            LOOKS
                .iter()
                .flat_map(move |&(l, _)| (0..4).map(move |f| Self::Gate(g, l, f)))
        });
        let doors = DOORS
            .iter()
            .map(|&(_, upper, open)| Self::Door { upper, open });
        let receivers = (0..RECEIVERS.len() as u8).map(Self::Receiver);
        let chips = [false, true]
            .into_iter()
            .flat_map(|set| (0..4).map(move |front| Self::Chip { set, front }));
        let tones = Tone::ALL.iter().map(|&(t, _)| Self::Indicator(t));
        let sensors = Sensor::ALL.iter().map(|&(s, _)| Self::Sensor(s));
        wires
            .chain(switches)
            .chain(sensors)
            .chain(lamps)
            .chain(tones)
            .chain(gates)
            .chain(doors)
            .chain(receivers)
            .chain(chips)
    }

    /// 方块全名。
    pub fn name(self) -> String {
        let look = |l: Look| LOOKS.iter().find(|x| x.0 == l).map_or("", |x| x.1);
        match self {
            Self::Wire(c) => format!("base:signal_wire{}", COLORS[usize::from(c)]),
            Self::Switch(s, on) => {
                let short = Switch::ALL.iter().find(|x| x.0 == s).map_or("", |x| x.1);
                format!("base:{short}{}", if on { "_on" } else { "" })
            }
            Self::Sensor(s) => {
                let short = Sensor::ALL.iter().find(|x| x.0 == s).map_or("", |x| x.1);
                format!("base:{short}")
            }
            Self::Lamp(l) => format!("base:signal_lamp{}", look(l)),
            Self::Indicator(t) => {
                let tone = Tone::ALL.iter().find(|x| x.0 == t).map_or("", |x| x.1);
                format!("base:indicator_lamp{tone}")
            }
            Self::Gate(g, l, f) => {
                let short = Gate::ALL.iter().find(|x| x.0 == g).map_or("", |x| x.1);
                format!("base:{short}{}{}", look(l), FACINGS[usize::from(f & 3)])
            }
            Self::Door { upper, open } => DOORS
                .iter()
                .find(|d| (d.1, d.2) == (upper, open))
                .map_or("", |d| d.0)
                .to_owned(),
            Self::Receiver(i) => RECEIVERS[usize::from(i)].to_owned(),
            Self::Chip { set, front } => format!(
                "base:signal_chip{}{}",
                if set { "_on" } else { "" },
                FACINGS[usize::from(front & 3)]
            ),
        }
    }

    /// 由方块全名认出种类。
    pub fn parse(name: &str) -> Option<Self> {
        Self::all().find(|p| p.name() == name)
    }

    /// 在电路核心里是哪种件。芯片要看装了什么，由 [`crate::Site`] 决定，这里是 `None`。
    pub(crate) fn part(self) -> Option<Part> {
        Some(match self {
            Self::Chip { .. } => return None,
            Self::Wire(color) => Part::Wire { color },
            Self::Switch(..) | Self::Sensor(_) => Part::Source,
            Self::Lamp(_) | Self::Indicator(_) | Self::Door { .. } | Self::Receiver(_) => {
                Part::Sink
            }
            Self::Gate(g, _, front) => {
                let (op, delay) = g.op();
                let dir = Dir::ALL[usize::from((front + 2) & 3)];
                Part::Gate { op, dir, delay }
            }
        })
    }

    /// 手动信号源该送出的强度。
    pub(crate) fn source_level(self) -> Option<u8> {
        match self {
            Self::Switch(_, on) => Some(if on { MAX_LEVEL } else { 0 }),
            _ => None,
        }
    }
}

/// 右键这一格后应换成的样子：拉杆换挡，按钮按下，有设置的元件换到下一种。
/// 其他方块（包括已经按下的按钮和由门规则管的木门）返回 `None`。
pub fn activate(piece: Piece) -> Option<Piece> {
    match piece {
        Piece::Switch(Switch::Lever, on) => Some(Piece::Switch(Switch::Lever, !on)),
        Piece::Switch(Switch::Button, false) => Some(Piece::Switch(Switch::Button, true)),
        Piece::Sensor(s) => s.cycled().map(Piece::Sensor),
        Piece::Gate(g, look, front) => g.cycled().map(|g| Piece::Gate(g, look, front)),
        _ => None,
    }
}
