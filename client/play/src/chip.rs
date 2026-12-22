//! 右键芯片：选好框就把框里的电路装进去；否则对着装好的芯片是拷贝，对着空白芯片是粘贴。
//!
//! 这里只决定这一下是什么意思，装配规则在 `mw_circuit::Site::fill`。

use crate::game::VoxelGame;
use crate::i18n::tr;
use crate::remote::RemoteCmd;
use mw_circuit::{Cell, ChipSource, Piece, Pieces, SheetError, Site, SHEET_SIDE};
use mw_world::{BlockAccess, BlockPos};
use mw_worldgen::dimension::DimensionId;

/// 上一片拷贝过的芯片：在哪个维度、哪一格。
#[derive(Default)]
pub(crate) struct ChipClip(Option<(DimensionId, Cell)>);

/// 右键一片芯片的意思。
enum Click {
    /// 装进这份内容。
    Fill(ChipSource),
    /// 记住这一片。
    Remember,
    /// 空白芯片，手上又没有可装的。
    Hint,
}

/// 装不成时给玩家看的话。
fn reason(e: &SheetError) -> String {
    let key = match e {
        SheetError::TooBig => "too_big",
        SheetError::NoPins => "no_pins",
        SheetError::TwoPins(_) => "two_pins",
        SheetError::ThinPin(_) => "thin_pin",
        SheetError::Nested(_) => "nested",
        SheetError::NoSource => "no_source",
        SheetError::Unloaded(_) => "unloaded",
        SheetError::NotChip | SheetError::Bad(_) => "failed",
    };
    tr(&format!("play.chip.{key}"))
}

fn outcome(done: &Result<(), SheetError>, from: ChipSource) -> String {
    match (done, from) {
        (Err(e), _) => reason(e),
        (Ok(()), ChipSource::Area(..)) => tr("play.chip.packed"),
        (Ok(()), ChipSource::Copy(_)) => tr("play.chip.pasted"),
    }
}

impl VoxelGame {
    /// 右键 `at`：是芯片就处理并返回真。
    pub(crate) fn use_chip(&mut self, at: BlockPos, notes: &mut Vec<String>) -> bool {
        let block = self.dim.streamer.world().block(at);
        let piece = block.and_then(|id| self.dim.circuit.piece(id));
        if !matches!(piece, Some(Piece::Chip { .. })) {
            return false;
        }
        let cell = [at.x, at.y, at.z];
        let set = self.dim.circuit.site_mut().sheet(cell).is_some();
        if let Some(from) = self.chip_click(cell, set, notes) {
            let done = self.dim.circuit.site_mut().fill(cell, from);
            let done = done.map(|piece| {
                let dim = &mut self.dim;
                dim.circuit
                    .show(&mut dim.streamer, &self.registry, cell, piece);
            });
            notes.push(outcome(&done, from));
        }
        true
    }

    /// 联机时右键 `at`：是芯片就按看得见的方块核对一遍，装得成才请服务端装。
    pub(crate) fn pick_remote_chip(&mut self, at: BlockPos, notes: &mut Vec<String>) -> bool {
        let pieces = Pieces::of_registry(&*self.registry);
        let block = self.dim.streamer.world().block(at);
        let Some(Piece::Chip { set, .. }) = block.and_then(|id| pieces.get(id)) else {
            return false;
        };
        let cell = [at.x, at.y, at.z];
        if let Some(from) = self.chip_click(cell, set, notes) {
            let done = self.rehearse(&pieces, cell, from);
            notes.push(outcome(&done, from));
            if done.is_ok() {
                self.push_remote_use(RemoteCmd::Chip { pos: cell, from });
            }
        }
        true
    }

    /// 用看得见的方块在一份空电路里试装，得到与服务端相同的结论。
    fn rehearse(&self, pieces: &Pieces, cell: Cell, from: ChipSource) -> Result<(), SheetError> {
        let world = self.dim.streamer.world();
        let see = |[x, y, z]: Cell| pieces.get(world.block(BlockPos::new(x, y, z))?);
        let (a, b) = match from {
            ChipSource::Area(a, b) => (a, b),
            ChipSource::Copy(other) => {
                let there = matches!(see(other), Some(Piece::Chip { set: true, .. }));
                return there.then_some(()).ok_or(SheetError::NoSource);
            }
        };
        let span = |k: usize| a[k].min(b[k])..=a[k].max(b[k]);
        if (0..3).any(|k| a[k].abs_diff(b[k]) >= SHEET_SIDE as u32) {
            return Err(SheetError::TooBig);
        }
        let mut site = Site::new();
        site.edit(cell, see(cell));
        for x in span(0) {
            for y in span(1) {
                for z in span(2) {
                    if world.block(BlockPos::new(x, y, z)).is_none() {
                        return Err(SheetError::Unloaded([x, y, z]));
                    }
                    if let Some(piece) = see([x, y, z]) {
                        site.edit([x, y, z], Some(piece));
                    }
                }
            }
        }
        site.draft(cell, from).map(|_| ())
    }

    /// 这一下是记住、提示还是要装；只有要装时返回内容的来源。
    fn chip_click(&mut self, cell: Cell, set: bool, notes: &mut Vec<String>) -> Option<ChipSource> {
        match self.click_means(set) {
            Click::Remember => {
                self.chip_clip.0 = Some((self.active_dimension().clone(), cell));
                notes.push(tr("play.chip.copied"));
            }
            Click::Hint => notes.push(tr("play.chip.hint")),
            Click::Fill(from) => return Some(from),
        }
        None
    }

    fn click_means(&mut self, set: bool) -> Click {
        let c = |p: BlockPos| [p.x, p.y, p.z];
        if let Some((a, b)) = self.take_selection() {
            return Click::Fill(ChipSource::Area(c(a), c(b)));
        }
        if set {
            return Click::Remember;
        }
        match &self.chip_clip.0 {
            Some((dim, from)) if dim == self.active_dimension() => {
                Click::Fill(ChipSource::Copy(*from))
            }
            _ => Click::Hint,
        }
    }
}
