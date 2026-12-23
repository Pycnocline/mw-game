//! 按图搭建：飞行机成批把材料运到现场放下。清单、批次和进度由 `mw-construct` 独占，本文件只接世界。
//!
//! 派出一批时只留出材料，仍记在箱子里；到场那一刻才从料源（见 `sources.rs`）扣，和放下的方块写进同一条
//! 交接日志。所以崩溃、撤销或拆掉工程仓都不用退料，每件材料始终只在一处。

use super::sources::{Bill, Draw, Sources};
use super::{Ground, Yard};
use crate::authority::command::chunk_of_block;
use crate::authority::exec_blocks::inside;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::bulk::group;
use crate::authority::wildlife::physics_view::PhysicsBlocks;
use anyhow::Result;
use mw_construct::{BuildPlan, JobId, Queue, Site, Supply};
use mw_crew::{Haul, Stall};
use mw_session::PlayerId;
use mw_world::body::{cells_of, fill_block, Body, Cell};
use mw_world::{BlockId, BlockPos, BlockRegistry, AIR};
use std::sync::Arc;

/// 一趟运多少格；创造模式不扣料，一趟多铺些。
const LOAD: usize = 64;
const FREE_LOAD: usize = 512;
/// 一次领货最多看多少格。
const SCAN: usize = 4096;

/// 一名玩家正在搭的一座。
pub(super) struct Build {
    /// 供料的工程仓。
    pub(super) depot: [i32; 3],
    queue: Queue,
    job: JobId,
    /// 存盘时按名字写方块用。
    blocks: Arc<PhysicsBlocks>,
    /// 上次领货时缺的方块，不存盘。
    missing: Vec<BlockId>,
}

impl Build {
    /// 空清单返回 `None`。
    pub(super) fn new(depot: [i32; 3], plan: BuildPlan, ground: &Ground) -> Option<Self> {
        let mut queue = Queue::default();
        let job = queue.push(plan)?;
        Some(Self::with(depot, queue, job, ground))
    }

    /// 由存档读回；读不出或已做完时返回 `None`。
    pub(super) fn revive(depot: [i32; 3], saved: &[u8], ground: &Ground) -> Option<Self> {
        let queue = mw_construct::decode(saved, &*ground.blocks)
            .inspect_err(|e| eprintln!("存档里的搭建任务读不出，已丢弃：{e}"))
            .ok()?;
        let job = queue.jobs().next()?;
        Some(Self::with(depot, queue, job, ground))
    }

    fn with(depot: [i32; 3], queue: Queue, job: JobId, ground: &Ground) -> Self {
        Self {
            depot,
            queue,
            job,
            blocks: ground.blocks.clone(),
            missing: Vec::new(),
        }
    }

    pub(super) fn encode(&self) -> Vec<u8> {
        mw_construct::encode(&self.queue, &*self.blocks)
    }

    /// 还没放好的格子。
    pub(super) fn upcoming(&self) -> impl Iterator<Item = mw_world::BlockPos> + '_ {
        self.queue.upcoming(self.job)
    }

    /// 还没放好的格数，0 就是搭完了。
    pub(super) fn remaining(&self) -> usize {
        let status = self.queue.status(self.job);
        status.map_or(0, |s| s.total.saturating_sub(s.done))
    }

    /// 正缺的材料：方块与还要的总数。
    pub(super) fn missing(&self) -> Vec<(BlockId, u32)> {
        let Some(status) = self.queue.status(self.job) else {
            return Vec::new();
        };
        let need = |b: &BlockId| Some((*b, *status.remaining.get(b)?));
        self.missing.iter().filter_map(need).collect()
    }
}

/// 还能领走的材料，按物品键；`None` 是创造模式。
struct Reserve<'a> {
    st: &'a AuthorityState,
    left: Option<Bill>,
}

impl Supply for Reserve<'_> {
    fn take(&mut self, block: BlockId, want: u32) -> u32 {
        let Some(left) = &mut self.left else {
            return want;
        };
        let have = item_of(self.st, block).and_then(|item| left.get_mut(&item));
        have.map_or(0, |n| {
            let got = want.min(*n);
            *n -= got;
            got
        })
    }
}

/// 只读的工地：不归下令者改、记着东西或站着人的格子当作还没加载，留到以后再看。
struct View<'a> {
    st: &'a AuthorityState,
    ground: &'a Ground,
    player: PlayerId,
    people: Vec<(PlayerId, [f32; 3])>,
}

impl View<'_> {
    fn open(&self, pos: BlockPos) -> bool {
        let at = [pos.x, pos.y, pos.z];
        self.st.grants.owns(self.player, chunk_of_block(&at))
            && !self.st.boxed(at)
            && inside(&self.people, pos) == 0
    }
}

impl View<'_> {
    /// 整机除主格外要占的格子都空着、也都归下令者改；单格方块总是放得下。
    fn body_fits(&self, home: BlockPos, block: BlockId) -> bool {
        let free = |b| self.ground.gives_way(b);
        cells_of(&*self.ground.blocks, home, block).all(|p| self.block(p).is_some_and(free))
    }
}

/// 整机主格以外各格要放的占位方块；图纸和清单里只列主格。
fn fills(
    blocks: &PhysicsBlocks,
    home: BlockPos,
    block: BlockId,
) -> impl Iterator<Item = (BlockPos, BlockId)> + '_ {
    let cells: &[Cell] = match blocks.body(block) {
        Some(Body::Home(cells)) => cells,
        _ => &[],
    };
    let cells = cells.iter();
    cells.filter_map(move |c| Some((home.offset(c.at), fill_block(blocks, c.link)?)))
}

impl Site for View<'_> {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        let now = self.st.block_at([pos.x, pos.y, pos.z])?;
        self.open(pos).then_some(now)
    }

    fn replaceable(&self, id: BlockId) -> bool {
        self.ground.gives_way(id) || self.ground.is_plain(id)
    }

    fn place(&mut self, _: &[(BlockPos, BlockId)]) {}
}

/// 核对一批时用：放得下的已经写进世界，剩下的都算没放成，回到队里。
struct Settled<'a>(View<'a>);

impl Site for Settled<'_> {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        self.0.st.block_at([pos.x, pos.y, pos.z])
    }

    fn replaceable(&self, _: BlockId) -> bool {
        false
    }

    fn place(&mut self, _: &[(BlockPos, BlockId)]) {}
}

/// 放下这种方块要用的物品。
fn item_of(st: &AuthorityState, block: BlockId) -> Option<String> {
    let name = st.block_names.get(block.0 as usize)?;
    mw_sandbox::mapping::item_for_block(st.players.registry(), name)
}

/// 一批格子要用的物品合计；有哪种方块没有对应物品时返回 `None`。
fn bill<'a>(
    st: &AuthorityState,
    cells: impl IntoIterator<Item = &'a (BlockPos, BlockId)>,
) -> Option<Bill> {
    let mut out = Bill::new();
    // 挖空的格子不用料。
    for (_, block) in cells.into_iter().filter(|c| c.1 != AIR) {
        *out.entry(item_of(st, *block)?).or_insert(0) += 1;
    }
    Some(out)
}

impl Yard<'_> {
    fn view(&self) -> View<'_> {
        View {
            st: self.st,
            ground: self.ground,
            player: self.player,
            people: self.st.people_here(),
        }
    }

    /// 给一架空闲飞行机派货：先接手没人运的批次，没有再领新的。
    pub(super) fn load(
        &mut self,
        build: &mut Build,
        carried: &[u64],
    ) -> Result<Option<Haul>, Stall> {
        let haul = |id, at: BlockPos| Haul {
            id,
            at: [at.x, at.y, at.z],
        };
        let batches = build.queue.batches(build.job);
        if let Some(b) = batches.iter().find(|b| !carried.contains(&b.id)) {
            return Ok(Some(haul(b.id, b.cells[0].0)));
        }
        let left = (!self.stock.free).then(|| {
            let mut left = Sources::find(self.st, self.player, self.stock.depot).stock();
            let held = batches.iter().flat_map(|b| &b.cells);
            for (item, n) in bill(self.st, held).unwrap_or_default() {
                left.entry(item)
                    .and_modify(|have| *have = have.saturating_sub(n));
            }
            left
        });
        let load = if self.stock.free { FREE_LOAD } else { LOAD };
        let mut reserve = Reserve { st: self.st, left };
        let view = self.view();
        let (batch, report) = build
            .queue
            .claim(build.job, &view, &mut reserve, SCAN, load);
        build.missing = match batch {
            Some(_) => Vec::new(),
            None => report.missing.keys().copied().collect(),
        };
        match batch {
            Some(b) => Ok(Some(haul(b.id, b.cells[0].0))),
            None if !build.missing.is_empty() => Err(Stall::NoMaterial),
            None => Ok(None),
        }
    }

    /// 一批运到现场：扣料和放下一起提交。料被人拿走了就一格也不放，整批回到队里。
    pub(super) fn unload(&mut self, build: &mut Build, id: u64) {
        let batches = build.queue.batches(build.job);
        let Some(batch) = batches.iter().find(|b| b.id == id) else {
            return;
        };
        let view = self.view();
        let ready: Vec<_> = { batch.cells.iter() }
            .filter(|(at, want)| {
                let now = view.block(*at);
                now.is_some_and(|now| now != *want && view.replaceable(now))
                    && view.body_fits(*at, *want)
            })
            .copied()
            .collect();
        if let Err(e) = self.land(&ready) {
            self.error = Some(e);
        }
        let mut settled = Settled(self.view());
        build.queue.finish(build.job, id, &mut settled);
    }

    fn land(&mut self, cells: &[(BlockPos, BlockId)]) -> Result<()> {
        if cells.is_empty() {
            return Ok(());
        }
        let mut drawn = Draw::default();
        if !self.stock.free {
            let sources = Sources::find(self.st, self.player, self.stock.depot);
            let taken = bill(self.st, cells).and_then(|want| sources.draw(self.st, &want));
            let Some(taken) = taken else {
                return Ok(());
            };
            drawn = taken;
        }
        let blocks = &*self.ground.blocks;
        let parts = cells.iter().flat_map(|&(p, b)| fills(blocks, p, b));
        let all = parts.chain(cells.iter().copied());
        let set: Vec<_> = all.map(|(p, b)| ([p.x, p.y, p.z], b)).collect();
        // 放下的是箱子就同时建好空容器。
        self.st
            .chests
            .create_placed(&self.st.block_table, &set, &mut drawn.boxes)?;
        let (edits, net) = (group(&set), drawn.net.as_ref());
        self.st.land_bulk_drawing(&edits, drawn.boxes, net)?;
        Ok(())
    }
}
