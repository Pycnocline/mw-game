//! 站在会转的大环上：跟着走不占速度预算，在环上照样限速、查碰撞，上下环不能借机穿墙或加速。
use super::*;
use crate::authority::{Aboard, TerrainModule};
use crate::dimension::{DimScope, DimensionId};
use mw_motion::{Drive, Quat, Seat};
use mw_ring::{RingShape, Zone};
use mw_runtime::{ModuleSet, WorldConfig};
use mw_space::Grid;
use mw_space_walk::Ring;
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos, NameTable};
use std::sync::Arc;

const STONE: BlockId = BlockId(1);
const TICKET: [u8; 32] = [21; 32];
const ME: PlayerId = PlayerId(1);

pub(super) struct Rig {
    pub(super) st: AuthorityState,
    lease: u64,
    sequence: u64,
    pub(super) space: u32,
    /// 环上与入场位置重合的那一点。
    pub(super) start: [f32; 3],
}

/// 出生点正好在一座朝上的外甲板上方。`walls` 是主世界的方块，`blocks` 是环上的，
/// 后者从 `start` 所在的格数起。
pub(super) fn rig(walls: &[[i32; 3]], blocks: &[[i32; 3]]) -> Result<Rig> {
    let mut chunks = BTreeMap::new();
    for x in -3..=2 {
        for y in -2..=2 {
            for z in -2..=1 {
                chunks.insert(ChunkPos::new(x, y, z), Chunk::default());
            }
        }
    }
    for &[x, y, z] in walls.iter().chain(&[[0, 0, 0]]) {
        let p = BlockPos::new(x, y, z);
        chunks.get_mut(&p.chunk()).unwrap().set(p.local(), STONE);
    }
    let names = Arc::new(NameTable::from_names(vec![
        "base:air".into(),
        "base:stone".into(),
        "base:chest".into(),
    ]));
    let positions: Vec<_> = chunks.keys().copied().collect();
    let mut modules = ModuleSet::new();
    modules.add(TerrainModule::new((*names).clone(), chunks));
    let world = modules.build(WorldConfig::default()).unwrap();
    let mut st = AuthorityState::for_test(
        world,
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    );
    for pos in positions {
        st.grants.grant(hash_ticket(&TICKET), ME, 1, pos)?;
    }
    let join = st.update_presence(&TICKET, &DimScope::main(), PlayerMove::default())?;

    let shape = RingShape::standard();
    let s = (0..80).find(|&s| {
        [-2, 0, 2]
            .iter()
            .all(|d| shape.zone(f64::from(s + d)) == Zone::Outer)
    });
    let start = [0.5, 2.0, s.unwrap() as f32 + 0.5];
    let wide = start.map(f64::from);
    let grid = Grid::Ring(shape);
    let up = grid.axes(wide)[1];
    let turn = Quat::about([0.0, 0.0, 1.0], up[0].atan2(up[1]));
    let at = turn.apply(grid.bend(wide));
    let seat = Seat {
        at: std::array::from_fn(|i| f64::from(join.pose.feet[i]) - at[i]),
        turn,
    };
    let base = start.map(|v| v.floor() as i32);
    let blocks: Vec<_> = blocks
        .iter()
        .map(|b| {
            (
                BlockPos::new(base[0] + b[0], base[1] + b[1], base[2] + b[2]),
                STONE,
            )
        })
        .collect();
    let drive = Drive::steady(0, 0.0, 1.0 / 120.0);
    let space = st.decks.add_ring(Ring { seat, drive }, &blocks);
    let mut rig = Rig {
        st,
        lease: join.lease,
        sequence: 0,
        space,
        start,
    };
    assert_eq!(rig.send(join.pose)?.feet, join.pose.feet);
    Ok(rig)
}

impl Rig {
    fn send(&mut self, pose: PlayerPose) -> Result<PlayerPose> {
        self.sequence += 1;
        let input = PlayerMove {
            lease: self.lease,
            sequence: self.sequence,
            pose: Some(pose),
        };
        let reply = self.st.update_presence(&TICKET, &DimScope::main(), input)?;
        Ok(reply.pose)
    }

    /// 报告站在环上离 `start` 这么远的地方，返回是否采纳。
    pub(super) fn ride(&mut self, by: [f32; 3]) -> Result<bool> {
        let aboard = Aboard {
            space: self.space,
            feet: std::array::from_fn(|i| self.start[i] + by[i]),
            ..Default::default()
        };
        let sent = PlayerPose {
            // 自报的主世界坐标不该有任何作用。
            feet: [9999.0; 3],
            aboard: Some(aboard),
            ..Default::default()
        };
        let kept = self.send(sent)?;
        assert_ne!(kept.feet, sent.feet);
        Ok(kept.aboard.is_some_and(|a| {
            let near = Grid::Ring(RingShape::standard())
                .near(a.feet.map(f64::from), aboard.feet.map(f64::from));
            (0..3).all(|i| (near[i] - f64::from(aboard.feet[i])).abs() < 1e-4)
        }))
    }

    /// 从主世界登上环，落点沿环离现在的位置 `along` 格。
    pub(super) fn ride_from_here(&mut self, along: f32) -> Result<bool> {
        let deck = self
            .st
            .decks
            .at(self.space, self.st.world.now_ms())
            .unwrap();
        let here = deck.placed.point_in(self.feet().map(f64::from));
        let mut by: [f32; 3] = std::array::from_fn(|i| here[i] as f32 - self.start[i]);
        by[0] += along;
        self.ride(by)
    }

    pub(super) fn leave(&mut self, feet: [f32; 3]) -> Result<bool> {
        let kept = self.send(PlayerPose {
            feet,
            ..Default::default()
        })?;
        Ok(kept.aboard.is_none() && kept.feet == feet)
    }

    pub(super) fn wait(&mut self, ms: u64) {
        let end = self.st.world.now_ms() + ms;
        while self.st.world.now_ms() < end {
            self.st.step_world().unwrap();
        }
    }

    pub(super) fn feet(&self) -> [f32; 3] {
        self.st.player_position(ME).unwrap()
    }
}

fn far(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

#[test]
fn standing_on_a_turning_ring_follows_it_without_moving() -> Result<()> {
    let mut rig = rig(&[], &[])?;
    let landed = rig.feet();
    assert!(rig.ride([0.0; 3])?);
    let kept = rig.st.presence.0[&ME].pose.aboard;
    for _ in 0..30 {
        rig.wait(100);
        // 两次上报之间，别人看到的位置也跟着环走。
        let moved = rig.feet();
        assert!(rig.ride([0.0; 3])?);
        assert_eq!(rig.feet(), moved);
        assert_eq!(rig.st.presence.0[&ME].pose.aboard, kept);
    }
    // 一百二十秒一圈，外沿每秒四格多。
    let gone = far(rig.feet(), landed);
    assert!((11.0..15.0).contains(&gone), "{gone}");
    // 人在别的维度时，这个维度里同号的结构不能带着他走。
    let deep = DimensionId::parse("expedition:deep").unwrap();
    rig.st.dims.declare(deep.clone());
    rig.st.dims.switch(ME, deep).unwrap();
    let last = rig.feet();
    rig.wait(1000);
    assert_eq!(rig.feet(), last);
    Ok(())
}

#[test]
fn walking_on_the_ring_has_the_usual_limits() -> Result<()> {
    let mut rig = rig(&[], &[[5, 0, 0], [5, 1, 0]])?;
    assert!(rig.ride([0.0; 3])?);
    rig.wait(300);
    // 往回走两格，越过首尾相接的地方。
    assert!(rig.ride([-2.0, 0.0, 0.0])?);
    assert!(!rig.ride([-9.0, 0.0, 0.0])?, "没有过去时间就不能走远");
    rig.wait(400);
    assert!(!rig.ride([-14.0, 0.0, 0.0])?, "一次最多补三分之一秒多");
    rig.wait(400);
    assert!(rig.ride([3.0, 0.0, 0.0])?);
    rig.wait(400);
    assert!(!rig.ride([7.0, 0.0, 0.0])?, "环上的墙挡人");
    rig.wait(400);
    assert!(rig.ride([3.0, 0.0, 1.0])?);
    rig.wait(400);
    assert!(rig.ride([7.0, 0.0, 1.0])?, "绕过墙可以走");
    rig.wait(400);
    assert!(!rig.ride([7.0, -6.0, 1.0])?, "不能钻进骨架");
    // 升到留人范围以外就不算在环上。
    for up in [4.0, 8.0, 12.0, 14.9] {
        rig.wait(400);
        assert!(rig.ride([7.0, up, 1.0])?, "{up}");
    }
    rig.wait(400);
    assert!(!rig.ride([7.0, 16.0, 1.0])?);
    Ok(())
}

#[test]
fn a_tower_keeps_its_climber_aboard() -> Result<()> {
    let tower: Vec<_> = (0..30).map(|y| [2, y, 0]).collect();
    let mut rig = rig(&[], &tower)?;
    assert!(rig.ride([0.0; 3])?);
    for up in [5.0, 10.0, 15.0, 19.0] {
        rig.wait(400);
        assert!(rig.ride([1.0, up, 0.0])?, "{up}");
    }
    rig.wait(400);
    assert!(!rig.ride([-2.0, 19.0, 0.0])?, "离塔远了就不算在环上");
    Ok(())
}

#[test]
fn a_teleport_takes_the_rider_off() -> Result<()> {
    let mut rig = rig(&[], &[])?;
    assert!(rig.ride([0.0; 3])?);
    let to = [-10.5, 3.0, 2.5];
    assert!(rig.st.teleport_player(ME, &TICKET, to));
    rig.wait(500);
    assert_eq!(rig.feet(), to);
    assert!(rig.st.presence.0[&ME].pose.aboard.is_none());
    Ok(())
}
