//! 件的种类，以及元件的真值规则。

use crate::{Cell, MAX_LEVEL};

/// 元件延时的上限，单位为步。
pub const MAX_DELAY: u8 = 8;

/// 水平方向，元件的输出朝向。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Dir {
    /// -z。
    North,
    /// +x。
    East,
    /// +z。
    South,
    /// -x。
    West,
}

impl Dir {
    /// 四个方向，顺序与编号一致。
    pub const ALL: [Self; 4] = [Self::North, Self::East, Self::South, Self::West];

    /// 顺时针转 `quarters` 个四分之一圈。
    pub fn turned(self, quarters: u8) -> Self {
        Self::ALL[(self as usize + quarters as usize) % 4]
    }

    /// 朝这个方向走一格。
    pub fn from(self, c: Cell) -> Cell {
        let (dx, dz) = [(0, -1), (1, 0), (0, 1), (-1, 0)][self as usize];
        [c[0].wrapping_add(dx), c[1], c[2].wrapping_add(dz)]
    }
}

/// 元件的运算。`a` 是背面输入，`l`、`r` 是左右两侧输入。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Op {
    /// 原样送出背面强度，用来延时和隔离。
    #[default]
    Pass,
    /// 反相：背面没有信号时满强度输出。
    Not,
    /// 与：两侧都有信号时满强度输出。
    And,
    /// 异或：两侧恰有一侧有信号时满强度输出。
    Xor,
    /// 比较：背面强度不低于两侧最大值时送出背面强度，否则为 0。
    Compare,
    /// 相减：背面强度减去两侧最大值，不低于 0。
    Subtract,
    /// 锁存：背面有信号就置位并保持，任一侧有信号就复位，同时出现按复位算。
    Latch,
}

impl Op {
    /// 全部运算，顺序与编号一致。
    pub const ALL: [Self; 7] = [
        Self::Pass,
        Self::Not,
        Self::And,
        Self::Xor,
        Self::Compare,
        Self::Subtract,
        Self::Latch,
    ];

    /// 由输入算输出，`held` 是上次算出的输出，只有锁存用到。
    #[inline]
    pub fn eval(self, a: u8, l: u8, r: u8, held: u8) -> u8 {
        let full = |on: bool| if on { MAX_LEVEL } else { 0 };
        let side = l.max(r);
        match self {
            Self::Pass => a,
            Self::Not => full(a == 0),
            Self::And => full(l > 0 && r > 0),
            Self::Xor => full((l > 0) != (r > 0)),
            Self::Compare => {
                if a >= side {
                    a
                } else {
                    0
                }
            }
            Self::Subtract => a.saturating_sub(side),
            Self::Latch if side > 0 => 0,
            Self::Latch if a > 0 => MAX_LEVEL,
            Self::Latch => held,
        }
    }
}

/// 摆在一格里的件。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Part {
    /// 信号线。面贴面且同色的连成一张网。
    Wire {
        /// 颜色编号，不同色互不相连。
        color: u8,
    },
    /// 信号源，向六个面输出，强度由宿主设置。
    #[default]
    Source,
    /// 逻辑元件：背面与两侧输入，正面输出。
    Gate {
        /// 运算。
        op: Op,
        /// 输出朝向。
        dir: Dir,
        /// 延时步数，1 至 [`MAX_DELAY`]，超出范围按最近的边界算。
        delay: u8,
    },
    /// 受控端，读六个面里最强的信号。
    Sink,
    /// 端口：每个面单独进出，给机器和封装好的电路用。面序见 [`crate::FACES`]，掩码的第 n 位对应第 n 面。
    /// 输出由宿主用 [`crate::Circuit::set_port`] 设置，输入的变化见 [`crate::Circuit::port_changes`]。
    Port {
        /// 往外送信号的面。
        outs: u8,
        /// 读外面信号的面。
        ins: u8,
    },
}
