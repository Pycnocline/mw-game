//! 右键载具和大环上的箱子、熔炉、工作台和机器：打开哪个窗口，窗口坐标上是什么方块。
use crate::base_state::{CHESTS_ID, FURNACES_ID};
use crate::game::{FrameOutput, VoxelGame};
use crate::pockets::pocketed;
use mw_space_store::SpaceKey;
use mw_world::{body::home_of, BlockId, BlockPos, BlockRegistry};

/// 载具上能打开的一格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::spaces) enum Opened {
    Chest(BlockPos),
    Furnace(BlockPos),
    Bench,
    Machine(BlockPos),
}

fn yard_core(game: &VoxelGame, key: SpaceKey) -> Option<BlockPos> {
    game.dim.spaces.yard.as_ref()?.fleet.core(key)
}

impl VoxelGame {
    /// 右键了载具或大环上的一格，能打开就记下来，由这一帧的结果交给界面。
    pub(in crate::spaces) fn open_aboard(&mut self, key: SpaceKey, cell: BlockPos) -> bool {
        // 点在整机的占位格上算点主格。
        let space = self.dim.spaces.spaces.get(key);
        let home = space.and_then(|s| home_of(s, &*self.registry, cell));
        let cell = home.map_or(cell, |(home, _)| home);
        let Some(block) = self.space_block(key, cell) else {
            return false;
        };
        let Some(cargo) = self.dim.spaces.yard.as_ref().map(|y| &y.cargo) else {
            return false;
        };
        let at = self.pouch(key, cell);
        let opened = if cargo.bench == Some(block) {
            Some(Opened::Bench)
        } else if cargo.furnace == Some(block) {
            let state = self.dim.simulation.edit(FURNACES_ID);
            state
                .and_then(|s| s.base.furnaces.pocket_furnace(at))
                .map(|_| Opened::Furnace(at))
        } else if cargo.chests.contains(&block) && self.remote_life.is_some() {
            // 联机时内容到了再装，见 `install_remote_chest`。
            Some(Opened::Chest(at))
        } else if cargo.chests.contains(&block) {
            let state = self.dim.simulation.edit(CHESTS_ID);
            state
                .and_then(|s| s.base.chests.pocket_chest(at, block))
                .map(|_| Opened::Chest(at))
        } else if self.machine_opens(key, cell, at) {
            // 联机时先开口问服务端，不能在车上打开的由它说。
            Some(Opened::Machine(at))
        } else {
            let idle = self.registry.def(block).is_some_and(|d| d.usable);
            if idle && yard_core(self, key).is_some_and(|core| core != cell) {
                let note = crate::i18n::tr("play.vehicle.idle");
                self.life.pending_notices.push(note);
            }
            None
        };
        self.dim.spaces.opened = opened;
        opened.is_some()
    }

    /// 这一格是不是能打开窗口的机器。联机时本机不知道哪些在转，除了载具核心和环上的都算。
    fn machine_opens(&self, key: SpaceKey, cell: BlockPos, at: BlockPos) -> bool {
        let block = self.space_block(key, cell);
        let usable = block.is_some_and(|b| self.registry.is_usable(b));
        let core = yard_core(self, key);
        let asks = self.remote_life.is_some() && core.is_some_and(|c| c != cell);
        usable && (self.works_at(at) || asks)
    }

    /// 窗口坐标是不是在载具或大环上。
    pub fn is_aboard(&self, at: BlockPos) -> bool {
        pocketed(at).is_some()
    }

    /// 把载具上打开的窗口填进这一帧的结果。
    pub(crate) fn show_opened(&mut self, out: &mut FrameOutput) {
        match self.dim.spaces.opened.take() {
            Some(Opened::Chest(at)) => out.chest = Some(at),
            Some(Opened::Furnace(at)) => out.furnace = Some(at),
            Some(Opened::Bench) => out.bench = true,
            Some(Opened::Machine(at)) => out.opened = Some(at),
            None => {}
        }
    }

    /// 窗口坐标上是什么方块，载具上的也认得。
    pub fn window_block(&self, at: BlockPos) -> Option<BlockId> {
        match pocketed(at) {
            Some((key, cell)) => self.space_block(key, cell),
            None => self.block(at),
        }
    }
}
