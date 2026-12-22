//! 指挥台的工程单位在单机里的落地：找工程仓、下命令、让飞行机改世界。
//!
//! 任务与飞行在 `mw-crew`；这里只决定一格能不能动、料从哪扣、挖出的东西放哪。
//! 材料和产出都走工程仓这个箱子，存档沿用箱子的；任务按维度存盘，见 `works`。

use crate::chests::Chest;
use crate::game::VoxelGame;
use crate::survival::{Mode, Survival};
use glam::Vec3;
use mw_command::Area;
#[cfg(feature = "factory")]
use mw_crew::Haul;
use mw_crew::{plan, Job, Outcome, Site, Stall, Task, DEPOT_BLOCK};
use mw_items::{ItemId, ItemStack};
use mw_world::{BlockPos, BlockRegistry, AIR, UNBREAKABLE};

/// 指挥台周围找工程仓的半径，格。
const DEPOT_REACH: i32 = 8;
/// 找地面时看多高、多深。
const ABOVE: i32 = 40;
const DEPTH: i32 = 96;

/// 工程单位要提示玩家的事。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrewNotice {
    /// 停工。
    Stalled(Stall),
    /// 任务全部做完。
    Finished,
}

impl VoxelGame {
    /// 指挥台附近的工程仓。
    pub fn find_depot(&self, post: [i32; 3]) -> Option<[i32; 3]> {
        let depot = self.registry.lookup(DEPOT_BLOCK)?;
        let span = -DEPOT_REACH..=DEPOT_REACH;
        let mut found = Vec::new();
        for dx in span.clone() {
            for dy in span.clone() {
                for dz in span.clone() {
                    let p = [post[0] + dx, post[1] + dy, post[2] + dz];
                    if self.block(BlockPos::new(p[0], p[1], p[2])) == Some(depot) {
                        found.push((dx * dx + dy * dy + dz * dz, p));
                    }
                }
            }
        }
        found.into_iter().min().map(|(_, p)| p)
    }

    /// 对若干区域下命令，返回新增的格数。`material` 是放置时用的物品。
    pub fn crew_order(
        &mut self,
        depot: [i32; 3],
        marks: &[(Area, Job)],
        material: Option<ItemId>,
    ) -> usize {
        let mut tasks = Vec::new();
        for &(area, job) in marks {
            let top = match job {
                Job::Level(to) => to + ABOVE,
                _ => depot[1] + ABOVE,
            };
            tasks.extend(plan(area, job, |x, z| self.surface_below(x, z, top, DEPTH)));
        }
        let count = tasks.len();
        if count > 0 {
            if tasks.iter().any(|t| t.fill) {
                self.dim.works.material = material.and_then(|i| self.bindings.block_of(i));
            }
            self.dim.works.crew.order(depot, tasks);
        }
        count
    }

    /// 这个物品能不能当填方的材料。
    pub fn crew_can_place(&self, item: ItemId) -> bool {
        self.bindings.block_of(item).is_some()
    }

    /// 撤销全部工程任务。
    pub fn crew_cancel(&mut self) {
        #[cfg(feature = "factory")]
        self.megabuild_abort_hauled();
        self.dim.works.crew.cancel();
    }

    /// 还没做完的格数。
    pub fn crew_remaining(&self) -> usize {
        self.dim.works.crew.remaining()
    }

    /// 飞行机位置与是否正在施工。
    pub fn crew_drones(&self) -> impl Iterator<Item = (Vec3, bool)> + '_ {
        self.dim.works.crew.drones()
    }

    /// 地面工程车位置与是否正在施工。
    pub fn crew_trucks(&self) -> impl Iterator<Item = (Vec3, bool)> + '_ {
        self.dim.works.crew.trucks()
    }

    /// 推进工程单位 `ms` 毫秒游戏时间。
    pub fn crew_tick(&mut self, ms: u32, survival: &mut Survival<'_>) -> Option<CrewNotice> {
        #[cfg(feature = "factory")]
        self.deploy_haulers();
        self.hold_sites(ms);
        let depot = self.dim.works.crew.home()?;
        let at = BlockPos::new(depot[0], depot[1], depot[2]);
        // 工程仓没载入时原地等；被拆了就收工。
        let now = self.block(at)?;
        if Some(now) != self.registry.lookup(DEPOT_BLOCK) {
            self.dim.works.crew.cancel();
            return None;
        }
        let mut crew = std::mem::take(&mut self.dim.works.crew);
        let done = crew.advance(
            ms,
            &mut Local {
                game: self,
                survival,
                depot: at,
            },
        );
        let stall = crew.take_new_stall();
        self.dim.works.crew = crew;
        stall
            .map(CrewNotice::Stalled)
            .or(done.then_some(CrewNotice::Finished))
    }
}

struct Local<'a, 'b> {
    game: &'a mut VoxelGame,
    survival: &'a mut Survival<'b>,
    depot: BlockPos,
}

impl Local<'_, '_> {
    fn dig(&mut self, at: BlockPos) -> Outcome {
        let game = &mut *self.game;
        let Some(id) = game.block(at) else {
            return Outcome::Unloaded;
        };
        let Some(def) = game.registry.def(id) else {
            return Outcome::Skip;
        };
        // 能右键使用的方块（机器、容器、指挥台）不挖。
        if id == AIR || !def.solid || def.usable || def.break_ms == UNBREAKABLE {
            return Outcome::Skip;
        }
        if at == self.depot || self.is_occupied_machine(at) {
            return Outcome::Skip;
        }
        if self.survival.mode == Mode::Survival {
            if let Some(item) = self.game.bindings.drop_of(id) {
                let Some(chest) = self.game.chest_at(self.depot) else {
                    return Outcome::Stall(Stall::DepotFull);
                };
                let mut chest = chest.write().unwrap_or_else(|e| e.into_inner());
                if !put(&mut chest, item) {
                    return Outcome::Stall(Stall::DepotFull);
                }
            }
        }
        self.write(at, AIR)
    }

    fn fill(&mut self, at: BlockPos) -> Outcome {
        let body = self.game.player.body.aabb(&self.game.player.cfg);
        let Some(now) = self.game.block(at) else {
            return Outcome::Unloaded;
        };
        let solid = self.game.registry.def(now).is_some_and(|d| d.solid);
        if solid || body.overlaps_cell(glam::IVec3::new(at.x, at.y, at.z)) {
            return Outcome::Skip;
        }
        let none = Outcome::Stall(Stall::NoMaterial);
        let Some(id) = self.game.dim.works.material else {
            return none;
        };
        if self.survival.mode == Mode::Survival {
            let Some(item) = self.game.bindings.item_of(id) else {
                return none;
            };
            let Some(chest) = self.game.chest_at(self.depot) else {
                return none;
            };
            let mut chest = chest.write().unwrap_or_else(|e| e.into_inner());
            if !take(&mut chest, item) {
                return none;
            }
        }
        self.write(at, id)
    }

    fn write(&mut self, at: BlockPos, id: mw_world::BlockId) -> Outcome {
        if self.game.set_block(at, id).is_none() {
            return Outcome::Skip;
        }
        self.game.dim.streamer.mark_interactive(at);
        Outcome::Done
    }

    #[cfg(feature = "factory")]
    fn is_occupied_machine(&mut self, at: BlockPos) -> bool {
        self.game
            .industry()
            .is_some_and(|i| i.read_machine(at, |_| ()).is_some())
    }

    #[cfg(not(feature = "factory"))]
    fn is_occupied_machine(&mut self, _at: BlockPos) -> bool {
        false
    }
}

impl Site for Local<'_, '_> {
    fn standable(&self, [x, y, z]: [i32; 3]) -> bool {
        let solid = |y| {
            let id = self.game.block(BlockPos::new(x, y, z))?;
            Some(self.game.registry.def(id).is_some_and(|d| d.solid))
        };
        solid(y - 1) == Some(true) && solid(y) == Some(false) && solid(y + 1) == Some(false)
    }

    fn work(&mut self, task: Task) -> Outcome {
        let [x, y, z] = task.pos;
        let at = BlockPos::new(x, y, z);
        if task.fill {
            self.fill(at)
        } else {
            self.dig(at)
        }
    }

    #[cfg(feature = "factory")]
    fn haul(&mut self, carried: &[u64]) -> Result<Option<Haul>, Stall> {
        self.game.haul_next(self.depot, carried)
    }

    #[cfg(feature = "factory")]
    fn deliver(&mut self, id: u64) {
        self.game.haul_deliver(self.depot, id);
    }
}

/// 往箱子里放一件；放不下返回 `false`。
pub(crate) fn put(chest: &mut Chest, item: ItemId) -> bool {
    if chest.space_for(item.0) == 0 {
        return false;
    }
    let max = chest.items.max_stack(item);
    let merge = chest
        .slots()
        .iter()
        .position(|s| s.is_some_and(|s| s.item == item && s.data.is_none() && s.count < max));
    let Some(i) = merge.or_else(|| chest.slots().iter().position(Option::is_none)) else {
        return false;
    };
    let count = chest.slots()[i].map_or(0, |s| s.count) + 1;
    chest
        .set_slot(i, Some(ItemStack::new(item, count)))
        .is_none()
}

/// 从箱子里取一件没有附加数据的物品。
pub(crate) fn take(chest: &mut Chest, item: ItemId) -> bool {
    let found = chest.slots().iter().enumerate().rev().find_map(|(i, s)| {
        let s = (*s)?;
        (s.item == item && s.data.is_none()).then_some((i, s))
    });
    let Some((i, stack)) = found else {
        return false;
    };
    chest.set_slot(i, Some(stack.with_count(stack.count - 1)));
    true
}
