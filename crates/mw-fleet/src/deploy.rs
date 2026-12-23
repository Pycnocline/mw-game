//! 放下一辆现成的载具：方块直接长在空间里，不经过世界。
use crate::catalog::Catalog;
use crate::fleet::{Berth, Fleet, State};
use crate::gather::{Stop, MOST};
use crate::ground::cell;
use crate::heading::Heading;
use crate::launch::{bounds, grid_of};
use mw_motion::Pose;
use mw_space_store::{SpaceKey, Spaces};
use mw_vehicle::Cell3;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry};

/// 地不平时最多往上抬几格找空位。
const LIFT: i32 = 2;

/// 一辆还没放下的载具：核心在原点，车头朝 -z。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kit(Vec<(BlockPos, BlockId)>);

impl Kit {
    /// 按现成图纸的编号（见 `mw-vehicle-plan`）建。没有这一种，或方块表里缺部件时返回 `None`。
    #[must_use]
    pub fn of_plan(id: &str, registry: &dyn BlockRegistry) -> Option<Self> {
        let plan = mw_vehicle_plan::plan(id)?;
        // 正面朝南，人从后面看着车头。存档的方块表只有名字对得上，所以按变体的名字找。
        let lookup = |name: &str| {
            let south = registry.lookup(&format!("{name}:south"));
            south.or_else(|| registry.lookup(name))
        };
        Self::build(plan.cells(), plan.core(), &lookup).ok()
    }

    /// 从格子和方块名建。`core` 是驾驶座在其中的位置，`lookup` 按名字找方块。
    ///
    /// # Errors
    ///
    /// 第一个找不到的方块名。
    pub fn build<'a>(
        cells: impl IntoIterator<Item = (Cell3, &'a str)>,
        core: Cell3,
        lookup: &dyn Fn(&str) -> Option<BlockId>,
    ) -> Result<Self, String> {
        cells
            .into_iter()
            .map(|(at, name)| {
                let id = lookup(name).ok_or_else(|| name.to_owned())?;
                Ok((
                    BlockPos::new(at[0], at[1], at[2]).offset(core.map(|v| -v)),
                    id,
                ))
            })
            .collect::<Result<_, _>>()
            .map(Self)
    }

    /// 摆在 `at` 时会盖住世界的哪些格子，最多抬高 [`LIFT`] 格也算上。宿主据此备好区块、核对权限。
    pub fn footprint(&self, at: BlockPos, heading: Heading) -> impl Iterator<Item = BlockPos> + '_ {
        let place = self.placing(at, heading);
        (0..=LIFT).flat_map(move |up| {
            let place = lifted(&place, up);
            self.0.iter().map(move |(p, _)| over(&place, *p))
        })
    }

    /// 车尾贴着 `at`、车头朝外，最低一层和 `at` 同高时的姿态。放的人站在车后，不会被压住。
    fn placing(&self, at: BlockPos, heading: Heading) -> Pose {
        let low = self.0.iter().map(|(p, _)| p.y).min().unwrap_or(0);
        let tail = self.0.iter().map(|(p, _)| p.z).max().unwrap_or(0);
        let [x, z] = heading.way();
        let core = at.offset([x * tail, -low, z * tail]);
        // 空间绕核心那一格的正中转。
        let turned = heading.opposite_rest();
        let mid = turned.way_out([0.5, 0.0, 0.5]);
        Pose {
            at: std::array::from_fn(|i| f64::from(cell(core)[i]) + [0.5, 0.0, 0.5][i] - mid[i]),
            ..turned
        }
    }
}

fn lifted(pose: &Pose, up: i32) -> Pose {
    let [x, y, z] = pose.at;
    Pose {
        at: [x, y + f64::from(up), z],
        ..*pose
    }
}

/// 空间里的一格此刻正中落在世界的哪一格。
fn over(pose: &Pose, p: BlockPos) -> BlockPos {
    let [x, y, z] = pose
        .point_out(cell(p).map(|v| f64::from(v) + 0.5))
        .map(|v| v.floor() as i32);
    BlockPos::new(x, y, z)
}

impl Fleet {
    /// 把 `kit` 放在世界里：车尾贴着 `at`，车头朝 `heading`，最低一层与 `at` 同高；
    /// 被挡住时往上抬几格再试。放下后就是一辆没人开的载具，世界不改动。
    ///
    /// `free` 说明世界里哪些方块可以占。
    ///
    /// # Errors
    ///
    /// 放不下的原因见 [`Stop`]，此时什么都没有改动。
    pub fn deploy(
        &mut self,
        world: &dyn BlockAccess,
        spaces: &mut Spaces,
        catalog: &Catalog,
        kit: &Kit,
        (at, heading): (BlockPos, Heading),
        free: &dyn Fn(BlockId) -> bool,
    ) -> Result<SpaceKey, Stop> {
        if kit.0.len() > MOST {
            return Err(Stop::TooMany);
        }
        if !kit.0.iter().any(|(_, b)| catalog.is_core(*b)) {
            return Err(Stop::NoCore);
        }
        let ground = kit.placing(at, heading);
        let mut pose = Err(Stop::Crowded);
        for up in 0..=LIFT {
            let tried = lifted(&ground, up);
            if self.open(world, spaces, kit, &tried, free)? {
                pose = Ok(tried);
                break;
            }
        }
        let pose = pose?;
        let key = spaces.create(None);
        let space = spaces.get_mut(key).ok_or(Stop::OutOfRange)?;
        let whole = kit.0.iter().all(|(p, b)| space.set(*p, *b).is_some());
        let heading = Heading::North;
        let grid = grid_of(space, catalog, heading);
        let bounds = bounds(space);
        let added = self.physics.add(grid, &heading.to_grid(&pose));
        let Some(id) = added.ok().filter(|_| whole) else {
            spaces.remove(key);
            return Err(Stop::OutOfRange);
        };
        let berth = Berth {
            state: State::Live(id),
            heading,
            core: Some(BlockPos::new(0, 0, 0)),
            loose: false,
            bounds,
            before: pose,
        };
        self.berths.insert(key, berth);
        Ok(key)
    }

    /// 摆在这个姿态时，世界和别的载具都没有挡着。
    fn open(
        &self,
        world: &dyn BlockAccess,
        spaces: &Spaces,
        kit: &Kit,
        pose: &Pose,
        free: &dyn Fn(BlockId) -> bool,
    ) -> Result<bool, Stop> {
        for (p, _) in &kit.0 {
            let at = over(pose, *p);
            if !free(world.block(at).ok_or(Stop::Unloaded(at))?) {
                return Ok(false);
            }
        }
        let mids: Vec<[f64; 3]> = kit
            .0
            .iter()
            .map(|(p, _)| pose.point_out(cell(*p).map(|v| f64::from(v) + 0.5)))
            .collect();
        Ok(self.berths.iter().all(|(key, b)| {
            let other = self.pose_of(b);
            let space = spaces.get(*key);
            mids.iter().all(|m| {
                let c = over_in(&other, *m);
                let inside = (0..3).all(|i| b.bounds.0[i] <= c[i] && c[i] <= b.bounds.1[i]);
                let block = |s: &mw_space_store::Space| s.get(BlockPos::new(c[0], c[1], c[2]));
                !inside || space.is_none_or(|s| block(s) == mw_world::AIR)
            })
        }))
    }
}

/// 世界里的一点落在另一个空间的哪一格。
fn over_in(pose: &Pose, p: [f64; 3]) -> Cell3 {
    pose.point_in(p).map(|v| v.floor() as i32)
}
