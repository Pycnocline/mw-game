//! #2895 熔星炉小环（480×80）与标准大环掉落物参考系几何回归测试。
use super::block_table::BlockTable;
use super::decks::Decks;
use super::drop_space::ServerSpaceDrops;
use mw_mod_drops::{
    DropEnv, DropLocation, DropsSnapshot, Field, HostDrops, SpaceResolver, DROPS_ID,
};
use mw_motion::{Quat, Seat, Time};
use mw_physics::DEFAULT_BASE_GRAVITY;
use mw_ring::RingShape;
use mw_runtime::{ModuleSet, RawCmd, WorldConfig};
use mw_space::Grid;
use mw_space_store::Wrap;
use mw_space_walk::Ring;
use mw_world::{BlockId, BlockPos, NameTable};
use std::sync::Arc;

struct DeckFloor;

impl Field for DeckFloor {
    fn solid(&self, cell: [i32; 3]) -> bool {
        cell[1] <= -1
    }
    fn wet(&self, _cell: [i32; 3]) -> bool {
        false
    }
    fn flow(&self, _cell: [i32; 3]) -> [f32; 2] {
        [0.0; 2]
    }
}

struct RingEnvResolver {
    ring: Ring,
    shape: RingShape,
    grid: Option<Grid>,
    phase_ms: i64,
}

impl SpaceResolver for RingEnvResolver {
    fn resolve(&self, _loc: &DropLocation, now_ms: u64) -> Option<(Arc<dyn Field>, DropEnv)> {
        let time = Time::from_ms(self.phase_ms + i64::try_from(now_ms).ok()?);
        let (_, sample) = self.ring.frame_sample_for(self.shape, time, [0.0; 3])?;
        let env = match self.grid {
            Some(g) => DropEnv::vacuum(sample).with_grid(g),
            None => DropEnv::vacuum(sample),
        };
        Some((Arc::new(DeckFloor), env))
    }
}

fn simulate_drop(
    ring: Ring,
    shape: RingShape,
    grid: Option<Grid>,
    phase_ms: i64,
    pos_mm: [i32; 3],
    ticks_50ms: usize,
) -> ([f32; 3], [f32; 3]) {
    let mut modules = ModuleSet::new();
    modules.add(
        HostDrops::new(true, None).with_space_resolver(Arc::new(RingEnvResolver {
            ring,
            shape,
            grid,
            phase_ms,
        })),
    );
    let mut world = modules
        .build(WorldConfig {
            tick_ms: 50,
            threads: 1,
            ..Default::default()
        })
        .unwrap();
    let payload = format!(
        "spawn_in {} {} {} 0 0 0 0 1 0 base:overworld 1 42 space:42",
        pos_mm[0], pos_mm[1], pos_mm[2]
    );
    world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op: 1,
            expected_revision: 0,
            payload: payload.into_bytes(),
        })
        .unwrap();
    for _ in 0..ticks_50ms {
        world.advance(50).unwrap();
    }
    let snap = world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
    let d = &snap.drops[0];
    (d.pos, d.vel)
}

#[test]
fn forge_ring_drops_settle_on_deck_at_bottom_side_and_top() {
    let shape = RingShape::for_dimensions(480, 80).unwrap();
    let g = DEFAULT_BASE_GRAVITY;
    let ring = Ring {
        seat: Seat {
            at: [0.0; 3],
            turn: Quat::IDENTITY,
        },
        drive: Ring::rated_drive(shape, 0, g, false),
    };
    let period_ms = shape.rated_period(g) * 1000.0;

    // 独立推导：额定转速下离心加速度 ω²·r₀ = g = 20 指向甲板（-h），切向为 0。
    for (label, frac) in [("bottom", 0.0), ("side", 0.25), ("top", 0.5)] {
        let phase_ms = (frac * period_ms).round() as i64;
        for u_mm in [27_500, 200_500] {
            let (pos, vel) = simulate_drop(
                ring,
                shape,
                Some(Grid::Ring(shape)),
                phase_ms,
                [u_mm, 500, 10_500],
                20, // 1.0 s = 120 * FIXED_DT
            );
            let u0 = u_mm as f32 / 1000.0;
            assert!(
                (pos[0] - u0).abs() < 0.05,
                "{label} u={u0}: pos={pos:?}, vel={vel:?}"
            );
            assert!(
                (pos[2] - 10.5).abs() < 0.05,
                "{label} u={u0}: pos={pos:?}, vel={vel:?}"
            );
            assert!(
                (0.1..=0.2).contains(&pos[1]),
                "{label} u={u0}: pos={pos:?}, vel={vel:?}"
            );
            assert!(
                vel[0].abs() < 0.05 && vel[2].abs() < 0.05,
                "{label} u={u0}: vel={vel:?}"
            );
        }
    }

    // 反证：不传环面格子时，格子坐标 u=27.5 被当成直角半径，产生显著切向漂移。
    let (bad_pos, bad_vel) = simulate_drop(ring, shape, None, 0, [27_500, 500, 10_500], 20);
    assert!(
        (bad_pos[0] - 27.5).abs() > 1.0 || bad_vel[0].abs() > 1.0,
        "without Grid::Ring drop should drift tangentially: pos={bad_pos:?}, vel={bad_vel:?}"
    );
}

#[test]
fn server_space_drops_attaches_ring_grid_for_forge_dimensions() {
    let shape = RingShape::for_dimensions(480, 80).unwrap();
    let ring = Ring {
        seat: Seat {
            at: [0.0; 3],
            turn: Quat::IDENTITY,
        },
        drive: Ring::rated_drive(shape, 0, DEFAULT_BASE_GRAVITY, false),
    };
    let names = vec!["base:air".to_owned(), "base:stone".to_owned()];
    let table_names = NameTable::from_names(names);
    let items = mw_sandbox::builtin().unwrap().0;
    let table = Arc::new(BlockTable::build(table_names.names(), &items).unwrap());
    let mut decks = Decks::default();
    let key = decks.ring_space_for_test(
        Wrap::new(480, 80),
        ring,
        &[(BlockPos::new(10, 0, 10), BlockId(1))],
    );

    let resolver = ServerSpaceDrops::default();
    let loc = DropLocation::in_space("base:overworld", key.0);
    resolver.sync("base:overworld", &decks, &table, 0, [loc.clone()]);
    let (_, env) = resolver.resolve(&loc, 100).unwrap();
    assert_eq!(env.grid, Some(Grid::Ring(shape)));
}

#[test]
fn standard_ring_drop_stays_radial_with_grid() {
    let shape = RingShape::standard();
    let g = DEFAULT_BASE_GRAVITY;
    let ring = Ring {
        seat: Seat {
            at: [0.0; 3],
            turn: Quat::IDENTITY,
        },
        drive: Ring::rated_drive(shape, 0, g, false),
    };
    let (pos, vel) = simulate_drop(
        ring,
        shape,
        Some(Grid::Ring(shape)),
        0,
        [200_500, 500, 10_500],
        20,
    );
    assert!((pos[0] - 200.5).abs() < 0.05, "pos={pos:?}, vel={vel:?}");
    assert!((pos[2] - 10.5).abs() < 0.05, "pos={pos:?}, vel={vel:?}");
    assert!((0.1..=0.2).contains(&pos[1]), "pos={pos:?}, vel={vel:?}");
}

#[test]
fn legacy_ring_drop_with_tangential_velocity_comes_to_rest() {
    let shape = RingShape::legacy();
    let ring = Ring {
        seat: Seat {
            at: [0.0; 3],
            turn: Quat::IDENTITY,
        },
        drive: mw_motion::Drive::steady(0, 0.0, 1.0 / 15.0),
    };
    let mut modules = ModuleSet::new();
    modules.add(
        HostDrops::new(true, None).with_space_resolver(Arc::new(RingEnvResolver {
            ring,
            shape,
            grid: Some(Grid::Ring(shape)),
            phase_ms: 0,
        })),
    );
    let mut world = modules
        .build(WorldConfig {
            tick_ms: 50,
            threads: 1,
            ..Default::default()
        })
        .unwrap();
    let payload = "spawn_in 500 125 10500 3000 0 0 0 1 0 base:overworld 1 42 space:42";
    world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op: 1,
            expected_revision: 0,
            payload: payload.as_bytes().to_vec(),
        })
        .unwrap();
    for _ in 0..40 {
        world.advance(50).unwrap();
    }
    let snap2 = world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
    let (p2, v2) = (snap2.drops[0].pos, snap2.drops[0].vel);
    assert!(
        v2[0].abs() < 1e-3 && v2[2].abs() < 1e-3,
        "2s 后应停下: pos={p2:?}, vel={v2:?}"
    );
    for _ in 0..260 {
        world.advance(50).unwrap();
    }
    let snap15 = world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
    let (p15, v15) = (snap15.drops[0].pos, snap15.drops[0].vel);
    assert!(
        (p15[0] - p2[0]).abs() < 1e-3
            && (p15[0] - 0.5).abs() <= 2.0
            && (p15[1] - 0.125).abs() < 0.05,
        "15s 后应保持静止贴地: p2={p2:?}, p15={p15:?}, v15={v15:?}"
    );
}
