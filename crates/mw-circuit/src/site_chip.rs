//! 芯片：装着图纸的方块。外面看是一个端口，里面每一步推进 [`CHIP_RATE`] 小步。
//!
//! 每步先推进外面的电路，再拿这一步的输入推进芯片，算出的输出下一步生效。
//! 静止的芯片不推进，直到某只输入脚变化。
//!
//! 有没有内容以世界里的方块为准：看到空白芯片就清掉内容。所以装好之后，宿主要把
//! [`Site::program`] 返回的方块和内容一起落进世界。

use crate::piece::Piece;
use crate::sheet::{Sheet, SheetError};
use crate::site::Site;
use mw_save::{Reader, Writer};
use mw_signal::{Cell, Chip, Dir, Part, FACES, MAX_LEVEL};
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Weak};

/// 外面走一步，芯片里走多少小步。
pub const CHIP_RATE: u32 = 20;

/// 芯片的内容从哪来。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChipSource {
    /// 两个对角之间（两端都算）的电路。
    Area(Cell, Cell),
    /// 同一维度里另一片芯片。
    Copy(Cell),
}

/// 一格芯片。
#[derive(Clone, Debug)]
struct Placed {
    sheet: Arc<Sheet>,
    front: u8,
    chip: Chip,
}

/// 一个维度的芯片。
#[derive(Clone, Debug, Default)]
pub(crate) struct Chips {
    placed: BTreeMap<Cell, Placed>,
    /// 还在动、下一步要推进的。
    awake: BTreeSet<Cell>,
    /// 空白的芯片。它们不在电路里，区块装卸时靠这里找到。
    pub(crate) blank: BTreeSet<Cell>,
    /// 用着的图纸，按内容的散列查。撞了散列就不共用，不影响结果。
    sheets: HashMap<u64, Weak<Sheet>>,
}

fn hash(bytes: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

/// 水平方向对应的面序号。
fn face(dir: u8) -> u8 {
    let [x, _, z] = Dir::ALL[usize::from(dir & 3)].from([0; 3]);
    let at = FACES.iter().position(|f| *f == [x, 0, z]);
    at.unwrap_or(0) as u8
}

impl Placed {
    fn new(sheet: Arc<Sheet>, front: u8) -> Self {
        let mut chip = Chip::new(sheet.design.clone());
        for &pin in &sheet.fixed {
            chip.set_input(pin, MAX_LEVEL);
        }
        Self { sheet, front, chip }
    }

    /// 各只脚：所在的面、是不是输出、在图纸里的编号。
    fn pins(&self) -> impl Iterator<Item = (u8, bool, usize)> + '_ {
        let pins = self.sheet.pins.iter().zip(&self.sheet.index);
        pins.map(|(p, &i)| (face(p.side + self.front), p.out, i))
    }

    fn part(&self) -> Part {
        let (mut outs, mut ins) = (0, 0);
        for (face, out, _) in self.pins() {
            *(if out { &mut outs } else { &mut ins }) |= 1 << face;
        }
        Part::Port { outs, ins }
    }
}

impl Chips {
    pub(crate) fn has(&self, cell: Cell) -> bool {
        self.placed.contains_key(&cell)
    }

    pub(crate) fn len(&self) -> usize {
        self.placed.len()
    }

    pub(crate) fn is_quiet(&self) -> bool {
        self.awake.is_empty()
    }

    fn clear(&mut self, cell: Cell) {
        self.placed.remove(&cell);
        self.awake.remove(&cell);
    }

    /// 内容是 `bytes` 的图纸：已经有就共用那一份。
    fn share(&mut self, bytes: &[u8]) -> Result<Arc<Sheet>, SheetError> {
        let key = hash(bytes);
        let old = self.sheets.get(&key).and_then(Weak::upgrade);
        if let Some(old) = old.filter(|s| s.bytes() == bytes) {
            return Ok(old);
        }
        let new = Arc::new(Sheet::load(bytes)?);
        // 没人用的图纸攒到与芯片一样多时清一次。
        if self.sheets.len() > 2 * self.placed.len() + 16 {
            self.sheets.retain(|_, s| s.strong_count() > 0);
        }
        self.sheets.insert(key, Arc::downgrade(&new));
        Ok(new)
    }

    /// 那一格变成了 `piece`：不再是芯片，或者是空白的，就丢掉内容。返回它在电路里该是什么件。
    pub(crate) fn seat(&mut self, cell: Cell, piece: Option<Piece>) -> Option<Part> {
        let Some(Piece::Chip { front, set }) = piece else {
            self.clear(cell);
            self.blank.remove(&cell);
            return piece.and_then(Piece::part);
        };
        if !set {
            self.clear(cell);
        }
        let Some(placed) = self.placed.get_mut(&cell) else {
            self.blank.insert(cell);
            return None;
        };
        if placed.front != front {
            // 换了朝向是另放的一片，从头开始。
            *placed = Placed::new(placed.sheet.clone(), front);
            self.awake.insert(cell);
        }
        Some(placed.part())
    }

    pub(crate) fn save(&self, w: &mut Writer) {
        // 内容相同的芯片共用一份 `Arc`，按出现的先后编号。
        let mut ids: HashMap<*const Sheet, u32> = HashMap::new();
        let mut sheets = Vec::new();
        for p in self.placed.values() {
            ids.entry(Arc::as_ptr(&p.sheet)).or_insert_with(|| {
                sheets.push(&p.sheet);
                sheets.len() as u32 - 1
            });
        }
        w.u32(sheets.len() as u32);
        for sheet in sheets {
            w.bytes(sheet.bytes());
        }
        w.u32(self.placed.len() as u32);
        for (&[x, y, z], p) in &self.placed {
            w.pos(BlockPos::new(x, y, z));
            w.u32(ids[&Arc::as_ptr(&p.sheet)]).u8(p.front);
            w.bytes(&p.chip.save());
        }
    }

    pub(crate) fn load(r: &mut Reader<'_>) -> Result<Self, String> {
        let mut chips = Self::default();
        let mut sheets = Vec::new();
        for _ in 0..r.u32()? {
            sheets.push(chips.share(r.bytes()?).map_err(|e| e.to_string())?);
        }
        for _ in 0..r.u32()? {
            let BlockPos { x, y, z } = r.pos()?;
            let sheet = sheets.get(r.u32()? as usize).ok_or("芯片没有图纸")?.clone();
            let front = r.u8()? & 3;
            let chip = Chip::load(sheet.design.clone(), r.bytes()?)?;
            let cell = [x, y, z];
            let placed = Placed { sheet, front, chip };
            chips.placed.insert(cell, placed);
            // 存档那一刻的输入变化可能还没看过，都推进一次再说。
            chips.awake.insert(cell);
        }
        Ok(chips)
    }
}

impl Site {
    /// 一个立方体区域里的件，连同空白芯片，升序。刚改过、还没生效的也算上。
    pub(crate) fn cells_in(&mut self, min: Cell, side: i32) -> BTreeSet<Cell> {
        self.circuit.settle();
        let inside = |c: &Cell| (0..3).all(|k| (0..side).contains(&c[k].wrapping_sub(min[k])));
        let slab = [min[0], i32::MIN, i32::MIN]..=[min[0].saturating_add(side), i32::MAX, i32::MAX];
        let blank = self.chips.blank.range(slab).copied().filter(inside);
        blank.chain(self.circuit.cells_in(min, side)).collect()
    }

    /// 芯片里装的图纸，空白芯片和别的方块是 `None`。
    pub fn sheet(&self, cell: Cell) -> Option<Vec<u8>> {
        self.chips
            .placed
            .get(&cell)
            .map(|p| p.sheet.bytes().to_vec())
    }

    /// 按 `from` 装好 `cell` 上的芯片，返回要写进世界的方块。装不成时什么都不变。
    pub fn fill(&mut self, cell: Cell, from: ChipSource) -> Result<Piece, SheetError> {
        let sheet = self.draft(cell, from)?;
        self.program(cell, &sheet)
    }

    /// 按 `from` 给 `cell` 上的芯片抄一份图纸，先不装。
    pub fn draft(&mut self, cell: Cell, from: ChipSource) -> Result<Vec<u8>, SheetError> {
        let Some(Piece::Chip { front, .. }) = self.shown.get(&cell).map(|s| s.piece) else {
            return Err(SheetError::NotChip);
        };
        match from {
            ChipSource::Area(a, b) => {
                let min = std::array::from_fn(|k| a[k].min(b[k]));
                let max = std::array::from_fn(|k| a[k].max(b[k]));
                self.capture(min, max, front)
            }
            ChipSource::Copy(other) => self.sheet(other).ok_or(SheetError::NoSource),
        }
    }

    /// `cell` 上的芯片装好之后的方块，别的方块是 `None`。
    pub fn filled(&self, cell: Cell) -> Option<Piece> {
        match self.shown.get(&cell)?.piece {
            Piece::Chip { front, .. } => Some(Piece::Chip { set: true, front }),
            _ => None,
        }
    }

    /// 给 `cell` 上的芯片装进图纸，从头开始运行。返回装好的方块，宿主要马上写进世界。
    pub fn program(&mut self, cell: Cell, sheet: &[u8]) -> Result<Piece, SheetError> {
        let Some(piece @ Piece::Chip { front, .. }) = self.filled(cell) else {
            return Err(SheetError::NotChip);
        };
        let placed = Placed::new(self.chips.share(sheet)?, front);
        if let Some(s) = self.shown.get_mut(&cell) {
            s.piece = piece;
        }
        self.circuit.place(cell, None);
        self.circuit.place(cell, Some(placed.part()));
        self.chips.placed.insert(cell, placed);
        self.chips.awake.insert(cell);
        self.chips.blank.remove(&cell);
        Ok(piece)
    }

    /// 外面刚走完一步：推进醒着的芯片，输出交给下一步。
    pub(crate) fn run_chips(&mut self) {
        if self.chips.placed.is_empty() {
            return;
        }
        let changed = self.circuit.port_changes().iter().map(|c| c.cell);
        let Chips { placed, awake, .. } = &mut self.chips;
        awake.extend(changed.filter(|c| placed.contains_key(c)));
        awake.retain(|cell| {
            let Some(p) = placed.get_mut(cell) else {
                return false;
            };
            let Placed { sheet, front, chip } = p;
            let pins = || {
                let pins = sheet.pins.iter().zip(&sheet.index);
                pins.map(|(p, &i)| (face(p.side + *front), p.out, i))
            };
            for (face, _, pin) in pins().filter(|p| !p.1) {
                chip.set_input(pin, self.circuit.port_input(*cell, face).unwrap_or(0));
            }
            chip.run(CHIP_RATE);
            for (face, _, pin) in pins().filter(|p| p.1) {
                self.circuit.set_port(*cell, face, chip.output(pin));
            }
            !chip.is_idle()
        });
    }
}
