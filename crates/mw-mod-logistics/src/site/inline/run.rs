//! 直插方块的运行集。

use super::{Inline, InlineCfg, InlineKind, RecipeInputs, FRONT, STEP};
use crate::site::containers::ChestAccess;
use crate::site::endpoint::open_store;
use mw_logistics::client::Shared;
use mw_logistics::logistics_machine_covers_later::{
    recipe_filter, InlineFilter, InlineRegulator, InlineSplitter, ItemFacts,
};
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_machine::{Factory, MachineProbe};
use mw_power::{LoadReq, Power, PowerClient};
use mw_world::{BlockAccess, BlockPos, World};
use std::collections::BTreeMap;

/// 过滤、分配、配方过滤的拍长（毫秒），每拍最多搬一件。待平衡。
pub const INLINE_INTERVAL_MS: u64 = 250;
/// 调节方块的拍长（毫秒），每拍放行一次设定件数。待平衡。
pub const REGULATOR_INTERVAL_MS: u64 = 1000;
/// 调节方块没设件数的物品一次最多搬这么多。
const UNSET_COUNT: u32 = 64;

fn no_facts(_: u32) -> ItemFacts<'static> {
    ItemFacts::default()
}

type Store = Shared<dyn ItemStore>;

enum Act {
    Filter(InlineFilter, Store),
    Regulator(InlineRegulator, Store),
    Splitter(InlineSplitter, Vec<Store>),
    Recipe(Box<MachineProbe>, RecipeInputs, Store),
}

struct Run {
    pos: BlockPos,
    from: Store,
    act: Act,
    next_ms: u64,
}

#[derive(Default)]
pub(super) struct RunSet {
    runs: Vec<Run>,
    pub(super) kinds: BTreeMap<BlockPos, InlineKind>,
    /// 分配方块轮到哪个出口、已给几件；重建与存档都带着。
    pub(super) turns: BTreeMap<BlockPos, (usize, u32)>,
}

fn lock(store: &Store) -> std::sync::RwLockWriteGuard<'_, dyn ItemStore + 'static> {
    store.write().unwrap_or_else(|e| e.into_inner())
}

impl Run {
    fn interval(&self) -> u64 {
        match self.act {
            Act::Regulator(..) => REGULATOR_INTERVAL_MS,
            _ => INLINE_INTERVAL_MS,
        }
    }

    fn step(&mut self, turns: &mut BTreeMap<BlockPos, (usize, u32)>) {
        let mut from = lock(&self.from);
        match &mut self.act {
            Act::Filter(filter, to) => {
                filter.transfer(&mut *from, &mut *lock(to), 1, &no_facts);
            }
            Act::Regulator(regulator, to) => {
                let to = &mut *lock(to);
                let mut capped = Capped(&mut *from);
                regulator.pass(&mut capped, to, &no_facts);
            }
            Act::Splitter(splitter, exits) => {
                let Some(stack) = from.take(1, &|_| true) else {
                    return;
                };
                let mut guards: Vec<_> = exits.iter().map(lock).collect();
                let mut refs: Vec<&mut dyn ItemStore> = guards
                    .iter_mut()
                    .map(|g| &mut **g as &mut dyn ItemStore)
                    .collect();
                let put = splitter.distribute(stack, &mut refs);
                if put < stack.count {
                    from.give(Stack {
                        count: stack.count - put,
                        ..stack
                    });
                }
                turns.insert(self.pos, (splitter.current(), splitter.given()));
            }
            Act::Recipe(machine, recipes, to) => {
                let inputs = machine.current_recipe().and_then(|id| recipes.get(&id));
                let inputs: &[u32] = inputs.map_or(&[], Vec::as_slice);
                let wanted = |item| recipe_filter(item, inputs).is_ok();
                let Some(stack) = from.take(1, &wanted) else {
                    return;
                };
                let put = lock(to).give(stack);
                if put < stack.count {
                    from.give(Stack {
                        count: stack.count - put,
                        ..stack
                    });
                }
            }
        }
    }
}

/// 来源的外壳：一次取货不超过 [`UNSET_COUNT`]。
struct Capped<'a>(&'a mut dyn ItemStore);

impl ItemStore for Capped<'_> {
    fn give(&mut self, stack: Stack) -> u32 {
        self.0.give(stack)
    }
    fn take(&mut self, max: u32, filter: &dyn Fn(u32) -> bool) -> Option<Stack> {
        self.0.take(max.min(UNSET_COUNT), filter)
    }
    fn peek(&self, filter: &dyn Fn(u32) -> bool) -> Option<Stack> {
        self.0.peek(filter)
    }
}

pub(super) struct SharedRuns(pub(super) Shared<RunSet>);

impl PowerClient for SharedRuns {
    fn requests(&self, _now_ms: u64) -> Vec<LoadReq> {
        Vec::new()
    }

    fn next_event_ms(&self, _now_ms: u64) -> Option<u64> {
        let set = self.0.read().unwrap_or_else(|e| e.into_inner());
        set.runs.iter().map(|r| r.next_ms).min()
    }

    fn step(&mut self, now_ms: u64, _granted: &[Power]) {
        let mut set = self.0.write().unwrap_or_else(|e| e.into_inner());
        let RunSet { runs, turns, .. } = &mut *set;
        for run in runs {
            while run.next_ms <= now_ms {
                run.next_ms += run.interval();
                run.step(turns);
            }
        }
    }
}

fn filter_of(cfg: &InlineCfg) -> InlineFilter {
    let mut filter = InlineFilter::default();
    if cfg.rule.is_some() {
        filter.select(cfg.allow.iter().copied());
        return filter;
    }
    for &item in &cfg.allow {
        filter.allow(item);
    }
    filter
}

impl Inline {
    pub(super) fn rebuild_runs<C: ChestAccess>(
        &mut self,
        world: &World,
        factory: &Factory,
        chests: &mut C,
        recipes: &dyn Fn(BlockPos) -> RecipeInputs,
    ) {
        let now = factory.plant.now_ms();
        let mut set = self.runs.write().unwrap_or_else(|e| e.into_inner());
        let old: BTreeMap<BlockPos, u64> = set.runs.drain(..).map(|r| (r.pos, r.next_ms)).collect();
        set.kinds.clear();
        set.turns.retain(|p, _| self.cells.contains(p));
        let count = self.item_count;
        for &pos in &self.cells {
            let Some(&(kind, facing)) = world.block(pos).and_then(|id| self.blocks.get(&id)) else {
                continue;
            };
            set.kinds.insert(pos, kind);
            let front = FRONT[usize::from(facing)];
            let back = [-front[0], -front[1], -front[2]];
            let source = pos.offset(back);
            let Some(from) = open_store(factory, chests, world, source, pos, Some(count)) else {
                continue;
            };
            let to_cell = pos.offset(front);
            let cfg = self.cfg.get(&pos).cloned().unwrap_or_default();
            let mut to = |at| open_store(factory, chests, world, at, pos, None);
            let act = match kind {
                InlineKind::Filter => to(to_cell).map(|s| Act::Filter(filter_of(&cfg), s)),
                InlineKind::Regulator => to(to_cell).map(|s| {
                    let mut regulator = InlineRegulator::default();
                    regulator.filter = filter_of(&cfg);
                    for (&item, &n) in &cfg.counts {
                        regulator.set_count(item, n);
                    }
                    Act::Regulator(regulator, s)
                }),
                InlineKind::Splitter => {
                    let exits: Vec<Store> = STEP
                        .iter()
                        .filter(|&&s| s != back)
                        .filter_map(|&s| to(pos.offset(s)))
                        .collect();
                    let shares = (0..exits.len())
                        .map(|i| cfg.shares.get(i).copied().unwrap_or(1))
                        .collect();
                    InlineSplitter::new(shares).map(|mut splitter| {
                        if let Some(&(cursor, given)) = set.turns.get(&pos) {
                            splitter.resume(cursor, given);
                        }
                        Act::Splitter(splitter, exits)
                    })
                }
                InlineKind::RecipeFilter => {
                    let id = factory.machines.machine_at(to_cell);
                    let probe = id.and_then(|id| factory.machine_probe(id));
                    probe
                        .zip(to(to_cell))
                        .map(|(p, s)| Act::Recipe(Box::new(p), recipes(to_cell), s))
                }
            };
            let Some(act) = act else {
                continue;
            };
            let mut run = Run {
                pos,
                from,
                act,
                next_ms: 0,
            };
            let step = run.interval();
            run.next_ms = old
                .get(&pos)
                .copied()
                .unwrap_or_else(|| (now / step + 1) * step);
            set.runs.push(run);
        }
    }
}
