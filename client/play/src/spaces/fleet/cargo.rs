//! 载具和大环上的箱子、熔炉和工作台：出发时内容跟着走，车上能打开，停车放回原样，撞碎了掉出来。
//!
//! 内容仍归底座的箱子表和熔炉表，只是换到口袋坐标，见 `crate::pockets`。
use crate::base_state::{CHESTS_ID, FURNACES_ID};
use crate::container_edits::transfer;
use crate::game::VoxelGame;
use crate::pockets::{self, pocket, pocketed};
use crate::survival::Survival;
use mw_fleet::{Moved, Outcome, Place, PINNED};
use mw_items::ItemStack;
use mw_mod_drops::{DropLocation, DEFAULT_DIM, DROPS_ID};
use mw_space_store::SpaceKey;
use mw_world::{BlockId, BlockPos, BlockRegistry, AIR};
use std::collections::BTreeSet;

/// 哪些方块能带着内容上车。
pub(super) struct Cargo {
    pub chests: Vec<BlockId>,
    pub furnace: Option<BlockId>,
    pub bench: Option<BlockId>,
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
    /// 方块搬了家，里面的东西跟着搬。`turn` 是摆正时转过几个直角。
    ///
    /// `idle` 是地上那些在车上要停工的方块：工厂认得的连同内容原样停放，其余的把里面的东西
    /// 拆出来放进口袋，停车时还给玩家。
    pub(super) fn move_cargo(&mut self, moved: &[Moved], turn: u8, idle: &[(BlockPos, BlockId)]) {
        let spot = |p: Place| match p {
            Place::World(p) => p,
            Place::Space(key, p) => pocket(key, p),
        };
        let all: Vec<_> = moved.iter().map(|m| (spot(m.from), spot(m.to))).collect();
        if let Some(state) = self.dim.simulation.edit(DROPS_ID) {
            let boards = |m: &&(BlockPos, BlockPos)| pocketed(m.1).is_some();
            state.settled.board(all.iter().filter(boards).copied());
        }
        // 停工的方块落地时已是一台空的，替它保管的东西留在口袋里，由 `return_strays` 归还。
        let stays = |game: &Self, &(from, to): &(BlockPos, BlockPos)| {
            let kept = pocketed(from).is_some() && !game.works_at(from);
            idle.iter().any(|(p, _)| *p == from)
                || kept && !game.window_block(to).is_some_and(|b| game.holds(b))
        };
        self.dim.spaces.strays = true;
        let moves: Vec<_> = all.iter().filter(|m| !stays(self, m)).copied().collect();
        self.rehome(&moves);
        self.haul_works(&all, turn);
    }

    /// 出发时提示哪些设备先停工；保不住流体、存电或设置的点名说清。
    pub(super) fn note_idle(&mut self, idle: &[(BlockPos, BlockId)]) {
        if idle.is_empty() {
            return;
        }
        let losing: BTreeSet<_> = idle.iter().map(|(_, b)| *b).collect();
        let losing = losing.into_iter().filter(|b| self.loses_aboard(*b));
        let names: BTreeSet<String> = losing
            .filter_map(|b| self.bindings.drop_of(b))
            .map(|i| crate::i18n::item_def_name(self.items().get(i)))
            .collect();
        let mut note = crate::i18n::tr("play.vehicle.asleep");
        if !names.is_empty() {
            let names = names.into_iter().collect::<Vec<_>>().join(", ");
            let lost = crate::i18n::tr("play.vehicle.loses").replace("{names}", &names);
            note = format!("{note} {lost}");
        }
        self.life.pending_notices.push(note);
    }

    fn holds(&self, block: BlockId) -> bool {
        let yard = self.dim.spaces.yard.as_ref();
        yard.is_some_and(|y| y.cargo.holds(block))
    }

    fn rehome(&mut self, moves: &[(BlockPos, BlockPos)]) {
        for id in [CHESTS_ID, FURNACES_ID] {
            if let Some(state) = self.dim.simulation.edit(id) {
                pockets::rehome(&mut state.base.chests, &mut state.base.furnaces, moves);
            }
        }
    }

    /// 这一格的口袋。大环上同一格有许多种写法，先归到一圈以内。
    pub(super) fn pouch(&self, key: SpaceKey, cell: BlockPos) -> BlockPos {
        let space = self.dim.spaces.spaces.get(key);
        pocket(key, space.map_or(cell, |s| s.normalize(cell)))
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
        let mut out = self.take_spilled(at);
        for id in [CHESTS_ID, FURNACES_ID] {
            if let Some(state) = self.dim.simulation.edit(id) {
                let base = &mut state.base;
                out.extend(pockets::empty(&mut base.chests, &mut base.furnaces, at));
            }
        }
        out
    }

    /// 取出来的东西给人：带附加数据的先进背包，`bag` 为真时其余的也先进背包，放不下的落在 `at`，
    /// 也就是哪个空间里的哪一点；`None` 是主世界。
    ///
    /// 掉落物存不下附加数据，返回还没处放的那些。
    pub(in crate::spaces) fn hand_out(
        &mut self,
        mut stacks: Vec<ItemStack>,
        (space, at): (Option<SpaceKey>, [f32; 3]),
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
                Some(r) => {
                    let loc = space.map_or_else(DropLocation::default, |k| {
                        DropLocation::in_space(DEFAULT_DIM, k.0)
                    });
                    self.drop_item_in(loc, at, r, items.max_stack(r.item), 0.5);
                }
                None => {}
            }
        }
        left
    }

    /// 撞碎、撞断以后：内容跟着方块去新的那一辆，方块没了的掉出来。
    pub(super) fn settle_cargo(&mut self, out: &Outcome, mut survival: Option<&mut Survival<'_>>) {
        let held = |game: &Self| {
            let base = &game.dim.simulation.state().base;
            let mut all = pockets::all(&base.chests, &base.furnaces);
            all.extend(game.works_pockets());
            all
        };
        if out.lost.is_empty() && out.split.is_empty() && out.gone.is_empty() {
            return;
        }
        let changed = out
            .lost
            .iter()
            .map(|l| l.from.0)
            .chain(out.gone.iter().copied());
        let changed: Vec<_> = changed
            .chain(out.split.iter().flat_map(|(old, new)| [*old, *new]))
            .collect();
        for key in changed {
            self.touch_works(key);
        }
        let had = held(self);
        if had.is_empty() {
            return;
        }
        let mut moves = Vec::new();
        for &at in &had {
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
        // 先跟着走，再倒出碎掉的：倒出时工厂会把没了方块的机器拆掉。
        if !moves.is_empty() {
            self.rehome(&moves);
            self.haul_works(&moves, 0);
        }
        for lost in &out.lost {
            let (key, cell) = lost.from;
            let at = elders(&out.split, key).map(|k| pocket(k, cell));
            for at in at.filter(|p| had.contains(p)).collect::<Vec<_>>() {
                self.spill(at, lost.at, survival.as_deref_mut());
            }
        }
        self.sync_works();
        self.drop_stowed();
        self.drop_spilled();
    }

    /// 倒出一个口袋。背包装不下的附加数据物品留在口袋里，以后再给。
    pub(super) fn spill(
        &mut self,
        at: BlockPos,
        to: [f32; 3],
        survival: Option<&mut Survival<'_>>,
    ) {
        let stacks = self.take_pocket(at);
        let left = self.hand_out(stacks, (None, to), false, survival);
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
        let feet = self.player.body.pos.as_vec3().to_array();
        for at in pockets::all(&base.chests, &base.furnaces) {
            // 方块还在车上的，东西归它保管；自己有窗口的机器例外，放在下面拿不到。
            let kept = |b: BlockId| self.holds(b) || b != AIR && !self.works_at(at);
            if !self.window_block(at).is_some_and(kept) {
                self.spill(at, feet, Some(&mut *s));
            }
        }
    }
}
