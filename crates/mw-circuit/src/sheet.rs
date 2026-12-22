//! 图纸：从世界里框出来的一块电路，封装进芯片用。
//!
//! 引脚元件的输入面朝着框外，就是那一侧的输入脚；输出面朝着框外，就是输出脚。每个侧面至多一只脚。
//! 侧面按相对芯片正面的方向记，所以芯片转了方向，脚也跟着转。

use mw_save::{Reader, Writer};
use mw_signal::{Cell, Design, Dir, Op, Part, MAX_DELAY};
use std::sync::Arc;

/// 框的一条边最多多少格。
pub const SHEET_SIDE: i32 = 64;
/// 框里最多多少格，与框选工具的上限一致。
pub const SHEET_CELLS: i64 = 4096;
const VERSION: u8 = 1;

/// 封装不成的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SheetError {
    /// 框太大。
    TooBig,
    /// 框里没有朝外的引脚。
    NoPins,
    /// 同一个侧面有两只脚，给出后一只的位置。
    TwoPins(Cell),
    /// 引脚的两头都在框外。
    ThinPin(Cell),
    /// 框里有别的芯片。
    Nested(Cell),
    /// 框里有一部分所在的区块还没载入，看不清它现在的样子。
    Unloaded(Cell),
    /// 那一格不是芯片。
    NotChip,
    /// 要拷贝的那一格没有装好的芯片。
    NoSource,
    /// 图纸字节读不出，附原因。
    Bad(String),
}

impl std::fmt::Display for SheetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooBig => write!(f, "框太大"),
            Self::NoPins => write!(f, "框里没有朝外的引脚"),
            Self::TwoPins(c) => write!(f, "同一侧有两只引脚：{c:?}"),
            Self::ThinPin(c) => write!(f, "引脚两头都在框外：{c:?}"),
            Self::Nested(c) => write!(f, "框里有别的芯片：{c:?}"),
            Self::Unloaded(c) => write!(f, "框里有一部分还没载入：{c:?}"),
            Self::NotChip => write!(f, "那一格不是芯片"),
            Self::NoSource => write!(f, "要拷贝的芯片不在了"),
            Self::Bad(why) => write!(f, "图纸读不出：{why}"),
        }
    }
}

impl std::error::Error for SheetError {}

/// 一只脚：相对正面的方向（0 正面，顺时针数），是不是输出，以及它在框外那一格。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Pin {
    pub side: u8,
    pub out: bool,
    /// 坐标以框的最小角为 1。
    pub cell: Cell,
}

/// 编译好的图纸。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Sheet {
    /// 存档与日志里的样子：元件与信号线、封装时开着的拉杆、引脚，坐标以框的最小角为 1，升序。
    bytes: Vec<u8>,
    pub pins: Vec<Pin>,
    pub design: Arc<Design>,
    /// 各只脚在 `design` 里的编号，与 `pins` 同序。
    pub index: Vec<usize>,
    /// 开着的拉杆在 `design` 里的输入编号。
    pub fixed: Vec<usize>,
}

impl Sheet {
    pub(crate) fn new(
        mut parts: Vec<(Cell, Part)>,
        mut lit: Vec<Cell>,
        mut pins: Vec<Pin>,
    ) -> Result<Self, SheetError> {
        parts.sort_unstable_by_key(|p| p.0);
        lit.sort_unstable();
        pins.sort_unstable();
        if pins.is_empty() {
            return Err(SheetError::NoPins);
        }
        if let Some(w) = pins.windows(2).find(|w| w[0].side == w[1].side) {
            return Err(SheetError::TwoPins(w[1].cell));
        }
        let mut all = parts.clone();
        all.extend(lit.iter().map(|&c| (c, Part::Source)));
        all.extend(pins.iter().map(|p| {
            let part = if p.out { Part::Sink } else { Part::Source };
            (p.cell, part)
        }));
        let design = Design::compile(&all).map_err(SheetError::Bad)?;
        let of = |want: Part, cell: Cell| {
            let same = design.parts().iter().filter(|p| p.1 == want);
            same.take_while(|p| p.0 < cell).count()
        };
        let pin = |p: &Pin| of(if p.out { Part::Sink } else { Part::Source }, p.cell);
        Ok(Self {
            index: pins.iter().map(pin).collect(),
            fixed: lit.iter().map(|&c| of(Part::Source, c)).collect(),
            design: Arc::new(design),
            bytes: write(&parts, &lit, &pins),
            pins,
        })
    }

    /// 编码。同样的图纸字节相同。
    pub(crate) fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub(crate) fn load(bytes: &[u8]) -> Result<Self, SheetError> {
        let (parts, lit, pins) = read(bytes).map_err(SheetError::Bad)?;
        Self::new(parts, lit, pins)
    }
}

fn write(parts: &[(Cell, Part)], lit: &[Cell], pins: &[Pin]) -> Vec<u8> {
    let mut w = Writer::new();
    let put = |w: &mut Writer, c: Cell| {
        for v in c {
            w.u8(v as u8);
        }
    };
    w.u8(VERSION).u32(parts.len() as u32);
    for &(cell, part) in parts {
        put(&mut w, cell);
        match part {
            Part::Gate { op, dir, delay } => {
                w.u8(1).u8(op as u8).u8(dir as u8).u8(delay);
            }
            Part::Wire { color } => {
                w.u8(0).u8(color);
            }
            _ => unreachable!("图纸里只有信号线和元件"),
        }
    }
    w.u32(lit.len() as u32);
    for &cell in lit {
        put(&mut w, cell);
    }
    w.u8(pins.len() as u8);
    for p in pins {
        w.u8(p.side).u8(u8::from(p.out));
        put(&mut w, p.cell);
    }
    w.finish()
}

type Lists = (Vec<(Cell, Part)>, Vec<Cell>, Vec<Pin>);

fn read(bytes: &[u8]) -> Result<Lists, String> {
    fn cell(r: &mut Reader<'_>) -> Result<Cell, String> {
        Ok([r.u8()?.into(), r.u8()?.into(), r.u8()?.into()])
    }
    fn count(r: &mut Reader<'_>) -> Result<u32, String> {
        Some(r.u32()?)
            .filter(|&n| i64::from(n) <= SHEET_CELLS)
            .ok_or_else(|| "件太多".into())
    }
    let mut r = Reader::new(bytes);
    if r.u8()? != VERSION {
        return Err("不认识的图纸版本".into());
    }
    let mut parts = Vec::new();
    for _ in 0..count(&mut r)? {
        let at = cell(&mut r)?;
        let part = match r.u8()? {
            0 => Part::Wire { color: r.u8()? },
            1 => {
                let op = *Op::ALL.get(usize::from(r.u8()?)).ok_or("未知的元件")?;
                let dir = *Dir::ALL.get(usize::from(r.u8()?)).ok_or("未知的朝向")?;
                let delay = r.u8()?;
                if !(1..=MAX_DELAY).contains(&delay) {
                    return Err("延时超出范围".into());
                }
                Part::Gate { op, dir, delay }
            }
            kind => return Err(format!("未知的件 {kind}")),
        };
        parts.push((at, part));
    }
    let lit = (0..count(&mut r)?)
        .map(|_| cell(&mut r))
        .collect::<Result<_, _>>()?;
    let mut pins = Vec::new();
    for _ in 0..r.u8()? {
        let (side, out) = (r.u8()?, r.u8()? != 0);
        if side > 3 {
            return Err("引脚方向超出范围".into());
        }
        let cell = cell(&mut r)?;
        pins.push(Pin { side, out, cell });
    }
    if !r.is_empty() {
        return Err("有多余字节".into());
    }
    Ok((parts, lit, pins))
}
