//! 载具和大环上的箱子、熔炉和工作台：出发时内容跟着走，车上能打开，停车放回原样，撞碎了掉出来。
//!
//! 内容仍归底座的箱子表和熔炉表，只是换到口袋坐标，见 `crate::pockets`。
use crate::base_state::{CHESTS_ID, FURNACES_ID};
use crate::container_edits::transfer;
use crate::game::{FrameOutput, VoxelGame};
use crate::pockets::{self, pocket, pocketed};
use crate::survival::Survival;
use mw_fleet::{Moved, Outcome, Place, PINNED};
use mw_items::ItemStack;
use mw_space_store::SpaceKey;
use mw_world::{BlockId, BlockPos, BlockRegistry, AIR};

/// 载具上能打开的一格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::spaces) enum Opened {
    Chest(BlockPos),
    Furnace(BlockPos),
    Bench,
}

/// 哪些方块能带着内容上车。
pub(super) struct Cargo {
    chests: Vec<BlockId>,
    furnace: Option<BlockId>,
    bench: Option<BlockId>,
}

impl Cargo {
    pub fn read(registry: &dyn BlockRegistry) -> Self {
        let fixed = PINNED.map(|n| registry.lookup(n));
        Self {
            chests: crate::chests_kinds::resolve(registry)
                .into_iter()
                .map(|k| k.0)
                .filter(|b| !fixed.contains(&Some(*b)))
                .collect(),
            furnace: registry.lookup(crate::furnaces::FURNACE_BLOCK),
            bench: registry.lookup("base:workbench"),
        }
    }

    pub fn takes(&self, block: BlockId) -> bool {
        self.holds(block) || self.bench == Some(block)
    }

    fn holds(&self, block: BlockId) -> bool {
        self.chests.contains(&block) || self.furnace == Some(block)
    }
}

/// 断开时哪辆分成哪辆；从 `key` 往回找，直到最初那辆。
fn elders(split: &[(SpaceKey, SpaceKey)], key: SpaceKey) -> impl Iterator<Item = SpaceKey> + '_ {
    std::iter::successors(Some(key), |k| {
        split.iter().find(|(_, new)| new == k).map(|(old, _)| *old)
    })
}

impl VoxelGame {
    /// 方块搬了家，里面的东西跟着搬。
    pub(super) fn move_cargo(&mut self, moved: &[Moved]) {
        let spot = |p: Place| match p {
            Place::World(p) => p,
            Place::Space(key, p) => pocket(key, p),
        };
        let moves: Vec<_> = moved.iter().map(|m| (spot(m.from), spot(m.to))).collect();
        self.rehome(&moves);
    }

    fn rehome(&mut self, moves: &[(BlockPos, BlockPos)]) {
        for id in [CHESTS_ID, FURNACES_ID] {
            if let Some(state) = self.dim.simulation.edit(id) {
                pockets::rehome(&mut state.base.chests, &mut state.base.furnaces, moves);
            }
        }
    }

    /// 这一格的口袋。大环上同一格有许多种写法，先归到一圈以内。
    fn pouch(&self, key: SpaceKey, cell: BlockPos) -> BlockPos {
        let space = self.dim.spaces.spaces.get(key);
        pocket(key, space.map_or(cell, |s| s.normalize(cell)))
    }

    /// 右键了载具或大环上的一格，能打开就记下来，由这一帧的结果交给界面。
    pub(in crate::spaces) fn open_aboard(&mut self, key: SpaceKey, cell: BlockPos) -> bool {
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
        } else {
            None
        };
        self.dim.spaces.opened = opened;
        opened.is_some()
    }

    /// 把载具上打开的窗口填进这一帧的结果。
    pub(crate) fn show_opened(&mut self, out: &mut FrameOutput) {
        match self.dim.spaces.opened.take() {
            Some(Opened::Chest(at)) => out.chest = Some(at),
            Some(Opened::Furnace(at)) => out.furnace = Some(at),
            Some(Opened::Bench) => out.bench = true,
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

    /// 能不能挖载具上的这一格：箱子里带附加数据的东西装不进背包时不许挖。
    pub(in crate::spaces) fn can_unpack(
        &self,
        key: SpaceKey,
        cell: BlockPos,
        survival: Option<&Survival<'_>>,
    ) -> bool {
        let base = &self.dim.simulation.state().base;
        let mut tagged = pockets::peek(&base.chests, &base.furnaces, self.pouch(key, cell));
        tagged.retain(|s| s.data.is_some());
        if tagged.is_empty() {
            return true;
        }
        let Some(s) = survival else { return false };
        let mut bag = s.inv.clone();
        tagged.into_iter().all(|stack| {
            transfer(stack, &base.items, s.items)
                .is_some_and(|stack| bag.give(s.items, stack).is_none())
        })
    }

    /// 取走载具一格里装的全部东西。
    pub(in crate::spaces) fn unpack(&mut self, key: SpaceKey, cell: BlockPos) -> Vec<ItemStack> {
        self.take_pocket(self.pouch(key, cell))
    }

    fn take_pocket(&mut self, at: BlockPos) -> Vec<ItemStack> {
        let mut out = Vec::new();
        for id in [CHESTS_ID, FURNACES_ID] {
            if let Some(state) = self.dim.simulation.edit(id) {
                let base = &mut state.base;
                out.extend(pockets::empty(&mut base.chests, &mut base.furnaces, at));
            }
        }
        out
    }

    /// 取出来的东西给人：带附加数据的先进背包，`bag` 为真时其余的也先进背包，放不下的落在 `at`。
    ///
    /// 掉落物存不下附加数据，返回还没处放的那些。
    pub(in crate::spaces) fn hand_out(
        &mut self,
        mut stacks: Vec<ItemStack>,
        at: [f32; 3],
        bag: bool,
        mut survival: Option<&mut Survival<'_>>,
    ) -> Vec<ItemStack> {
        let items = self.dim.simulation.state().base.items.clone();
        stacks.sort_by_key(|s| s.data.is_none());
        let mut left = Vec::new();
        for stack in stacks {
            let mut rest = Some(stack);
            if let Some(s) = survival.as_deref_mut() {
                if bag || stack.data.is_some() {
                    if let Some(theirs) = transfer(stack, &items, s.items) {
                        let over = s.inv.give(s.items, theirs);
                        rest = over.map(|o| stack.with_count(o.count));
                    }
                }
            }
            match rest {
                Some(r) if r.data.is_some() => left.push(r),
                Some(r) => self.drop_item(at, r, items.max_stack(r.item), 0.5),
                None => {}
            }
        }
        left
    }

    /// 撞碎、撞断以后：内容跟着方块去新的那一辆，方块没了的掉出来。
    pub(super) fn settle_cargo(&mut self, out: &Outcome, mut survival: Option<&mut Survival<'_>>) {
        let held = |game: &Self| {
            let base = &game.dim.simulation.state().base;
            pockets::all(&base.chests, &base.furnaces)
        };
        if out.lost.is_empty() && out.split.is_empty() && out.gone.is_empty() {
            return;
        }
        let had = held(self);
        if had.is_empty() {
            return;
        }
        for lost in &out.lost {
            let (key, cell) = lost.from;
            let at = elders(&out.split, key).map(|k| pocket(k, cell));
            for at in at.filter(|p| had.contains(p)).collect::<Vec<_>>() {
                self.spill(at, lost.at, survival.as_deref_mut());
            }
        }
        let mut moves = Vec::new();
        for at in held(self) {
            let Some((key, cell)) = pocketed(at) else {
                continue;
            };
            let heir = out.split.iter().map(|(_, new)| *new).find(|new| {
                *new != key
                    && elders(&out.split, *new).any(|k| k == key)
                    && self.space_block(*new, cell).is_some_and(|b| b != AIR)
            });
            if let Some(new) = heir {
                moves.push((at, pocket(new, cell)));
            }
        }
        if !moves.is_empty() {
            self.rehome(&moves);
        }
    }

    /// 倒出一个口袋。背包装不下的附加数据物品留在口袋里，以后再给。
    pub(super) fn spill(
        &mut self,
        at: BlockPos,
        to: [f32; 3],
        survival: Option<&mut Survival<'_>>,
    ) {
        let stacks = self.take_pocket(at);
        let left = self.hand_out(stacks, to, false, survival);
        if left.is_empty() {
            return;
        }
        if let Some(state) = self.dim.simulation.edit(CHESTS_ID) {
            pockets::keep(&mut state.base.chests, at, left);
            self.dim.spaces.strays = true;
        }
    }

    /// 口袋所属的方块已经没了，东西还在：玩家背包有空就给他。
    pub(super) fn return_strays(&mut self, survival: Option<&mut Survival<'_>>) {
        let Some(s) = survival.filter(|_| self.dim.spaces.strays) else {
            return;
        };
        if s.inv.inv.slots().iter().all(Option::is_some) {
            return;
        }
        self.dim.spaces.strays = false;
        let base = &self.dim.simulation.state().base;
        let feet = self.player.body.pos.to_array();
        for at in pockets::all(&base.chests, &base.furnaces) {
            let block = self.window_block(at);
            let yard = self.dim.spaces.yard.as_ref();
            if !block.is_some_and(|b| yard.is_some_and(|y| y.cargo.holds(b))) {
                self.spill(at, feet, Some(&mut *s));
            }
        }
    }
}
