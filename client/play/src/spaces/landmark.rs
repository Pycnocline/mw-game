//! 区块没载入的地方，巨型建筑照蓝图画一份简化的：熔星炉远远地在转的大环、炉体，还有双塔天桥。
//!
//! 有环就有炉体，两者一起出现、一起消失。环的归属和摆放都存盘，所以读档时离得再远也知道炉子在哪。
//! 画法在 `mw-landmark`；加别的巨型建筑，就在 [`SpaceHost::giants`] 里加上名字和原点，在 [`cells`]
//! 里给出方块清单。
use super::draw::{SpaceDraws, SpaceFrame};
use super::SpaceHost;
use crate::game::VoxelGame;
use mw_forge_ring::{Forge, Upkeep};
use mw_landmark::{Cells, Landmarks, Name};
use mw_mod_structure::{star_forge_blueprint, Facing, Slot, STAR_FORGE_CORE};
use mw_stream::ChunkStreamer;
use mw_world::{BlockPos, BlockRegistry, Registry};

/// 从这里起编号，避开存盘的空间和斜环。
const FIRST_ID: u32 = 3 << 30;

/// 熔星炉朝四个方向各一个名字，次序同 [`Facing::ALL`]。
const STAR_FORGE: [&str; 4] = [
    "star_forge/0",
    "star_forge/1",
    "star_forge/2",
    "star_forge/3",
];

const SKY_TOWERS: &str = "sky_towers";

/// 一座建筑刚落成时的全部方块。可空缺的格子不画。
fn cells(&(name, at): &Name, registry: &Registry) -> Cells {
    if name == SKY_TOWERS {
        return tower_cells(at, registry);
    }
    let Some(facing) = STAR_FORGE.iter().position(|n| *n == name) else {
        return Cells::new();
    };
    let facing = Facing::ALL[facing];
    let Some(forge) = star_forge_blueprint(registry) else {
        return Cells::new();
    };
    let block = |slot: &Slot| match slot {
        Slot::Shell { allowed, optional }
        | Slot::Port {
            allowed, optional, ..
        } => allowed.first().copied().filter(|_| !optional),
    };
    let all = forge.cells.iter();
    all.filter_map(|c| Some((at.offset(facing.rotate(c.at)), block(&c.slot)?)))
        .collect()
}

fn tower_cells(at: BlockPos, registry: &Registry) -> Cells {
    let block = |(c, name): ([i32; 3], &str)| {
        let id = registry.lookup(&format!("base:{name}"))?;
        Some((at.offset(c), id))
    };
    crate::sky_towers::cells().filter_map(block).collect()
}

impl SpaceHost {
    pub(crate) fn add_tower(&mut self, at: BlockPos) {
        if !self.towers.contains(&at) {
            self.towers.push(at);
        }
    }

    /// 有环的熔星炉：控制器和朝向，以及最后一次看到时怎么样。联机时服务端只给附近的。
    fn ringed_forges(&self) -> impl Iterator<Item = (BlockPos, Facing, Upkeep)> + '_ {
        self.owners.iter().filter_map(|(key, o)| {
            let forge = Forge::of_ring(o.controller, self.rings.get(key)?)?;
            Some((o.controller, forge.facing, o.upkeep))
        })
    }

    /// 有环而且完好的熔星炉。缺了几块的不转也不亮。
    pub(super) fn whole_forges(&self) -> impl Iterator<Item = (BlockPos, Facing)> + '_ {
        let whole = |&(.., upkeep): &(_, _, Upkeep)| upkeep == Upkeep::Whole;
        (self.ringed_forges().filter(whole)).map(|(at, facing, _)| (at, facing))
    }

    /// 读档时就在远处、控制器还没载入过的熔星炉里，存档时点着的那些的炉心。
    pub(crate) fn lit_afar(&self, was_lit: impl Fn(BlockPos) -> bool) -> Vec<BlockPos> {
        let core = |at: BlockPos, facing: Facing| at.offset(facing.rotate(STAR_FORGE_CORE));
        let lit = self.whole_forges().filter(|(at, _)| was_lit(*at));
        lit.map(|(at, facing)| core(at, facing)).collect()
    }

    /// 现在有哪些巨型建筑。
    fn giants(&self) -> Vec<Name> {
        // 炉子拆掉、只剩环的没有炉体。
        let name = |(at, facing, upkeep): (BlockPos, Facing, Upkeep)| {
            if upkeep == Upkeep::Gone {
                return None;
            }
            let i = Facing::ALL.iter().position(|f| *f == facing)?;
            Some((STAR_FORGE[i], at))
        };
        let towers = self.towers.iter().map(|&at| (SKY_TOWERS, at));
        self.ringed_forges()
            .filter_map(name)
            .chain(towers)
            .collect()
    }

    /// 把远景轮廓加进这一帧的画面。
    pub(super) fn paint_landmarks(&mut self, streamer: &ChunkStreamer, out: &mut SpaceDraws) {
        let wanted = self.giants();
        if self.landmarks.is_none() {
            let (Some(registry), Some(slots)) = (&self.registry, self.painter.slots()) else {
                return;
            };
            if wanted.is_empty() {
                return;
            }
            self.landmarks = Some(Landmarks::new(registry.clone(), slots.clone(), FIRST_ID));
        }
        let Some(all) = &mut self.landmarks else {
            return;
        };
        all.follow(&wanted, |&name| {
            move |registry: &Registry| cells(&name, registry)
        });
        out.gone.extend(all.take_gone());
        let draws = all.frame(self.outlook.eye, self.outlook.sight, |c| streamer.draws(c));
        out.frames.extend(draws.into_iter().map(|d| SpaceFrame {
            id: d.id,
            place: d.place,
            cut: false,
            hidden: d.hidden,
            bend: None,
            meshes: d.meshes,
            removed: d.removed,
        }));
    }
}

impl VoxelGame {
    pub(super) fn landmark_reach(&self, eye: glam::Vec3) -> f32 {
        let host = &self.dim.spaces;
        let all = host.landmarks.as_ref();
        all.map_or(0., |l| l.reach(eye, host.outlook.sight))
    }
}
