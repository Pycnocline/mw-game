//! 无核心下落体：加速、整柱落回、高落不自碎、放不下转掉落物、非竖直重力/大环与上限。
mod common;

use common::{Yard, FLOOR};
use mw_fleet::{RingDeck, SpaceKey, Spaces, Stop, UniformGravity, LOOSE_MOST, MOST};
use mw_motion::{Pose, Quat};
use mw_physics::{MaterialDef, MaterialId};
use mw_world::{BlockDef, BlockId, BlockPos, BlockRegistry, ChunkPos, HarvestReq, ToolKind, AIR};

fn sand_block(y: &mut Yard) -> BlockId {
    if let Some(id) = y.registry.lookup("base:sand") {
        return id;
    }
    let mut def = BlockDef::solid("base:sand", 0);
    def.harvest = Some(HarvestReq {
        kind: ToolKind::Shovel,
        min_tier: 0,
    });
    def.falling = true;
    let id = y.registry.register(def).unwrap();
    let ground = [y.id("base:grass"), y.id("base:stone"), id];
    y.catalog = mw_fleet::Catalog::read(&y.registry, y.registry.len(), |b| ground.contains(&b));
    id
}

fn free_air(b: BlockId) -> bool {
    b == AIR
}

fn settle_all(y: &mut Yard, steps: usize) -> (usize, usize, usize, usize) {
    let (mut parked, mut lost, mut ground, mut split) = (0, 0, 0, 0);
    for _ in 0..steps {
        let out = y.run(0.1);
        lost += out.lost.len();
        ground += out.ground.len();
        split += out.split.len();
        let c = y
            .fleet
            .clear_wrecks(&mut y.world, &mut y.spaces, &y.catalog, &free_air);
        parked += c.parked.len();
        lost += c.lost.len();
        if y.fleet.is_empty() {
            break;
        }
    }
    (parked, lost, ground, split)
}

fn drop(y: &mut Yard, cells: &[(BlockPos, BlockId)]) -> SpaceKey {
    y.fleet
        .loose(&mut y.world, &mut y.spaces, &y.catalog, cells)
        .unwrap()
}

#[test]
fn single_sand_accelerates_and_parks_back_in_column() {
    let mut y = Yard::new();
    let sand = sand_block(&mut y);
    let g = 9.81_f64;
    y.fleet
        .set_gravity_field(UniformGravity::with_accel([0.0, -g, 0.0]).unwrap());
    let start = BlockPos::new(5, FLOOR + 15, 5);
    y.set(start, sand);

    let key = drop(&mut y, &[(start, sand)]);
    assert_eq!(y.block(start.x, start.y, start.z), AIR);
    assert_eq!(y.fleet.core(key), None);
    assert_eq!(y.fleet.pose(key).unwrap().velocity, [0.0; 3]);

    y.run(0.5);
    let d_half = f64::from(start.y) - y.fleet.pose(key).unwrap().at[1];
    y.run(0.5);
    let d_full = f64::from(start.y) - y.fleet.pose(key).unwrap().at[1];
    let (expect_half, expect_full) = (0.5 * g * 0.25, 0.5 * g);
    assert!((d_half - expect_half).abs() < 0.25, "{d_half:.3}");
    assert!((d_full - expect_full).abs() < 0.5, "{d_full:.3}");
    assert!(d_full > d_half * 3.2, "{d_half:.3} -> {d_full:.3}");

    let (parked, lost, ground, split) = settle_all(&mut y, 80);
    assert!(y.fleet.is_empty());
    assert_eq!((parked, lost, ground, split), (1, 0, 0, 0));
    assert_eq!(y.block(5, FLOOR + 1, 5), sand);
}

#[test]
fn high_drop_sand_does_not_shatter_or_break_ground() {
    let mut y = Yard::new();
    y.fleet.tune_mut().break_ground = true;
    let sand = sand_block(&mut y);
    let start = BlockPos::new(4, FLOOR + 40, 4);
    y.set(start, sand);
    let key = drop(&mut y, &[(start, sand)]);
    let (parked, lost, ground, split) = settle_all(&mut y, 120);
    assert!(y.fleet.is_empty(), "剩余姿态={:?}", y.fleet.pose(key));
    assert_eq!((parked, lost, ground, split), (1, 0, 0, 0));
    assert_eq!(y.block(4, FLOOR + 1, 4), sand);
}

#[test]
fn sand_column_falls_and_parks_as_one_cluster() {
    let mut y = Yard::new();
    y.fleet.tune_mut().break_ground = true;
    let sand = sand_block(&mut y);
    let height = 10_i32;
    let cells: Vec<(BlockPos, BlockId)> = (0..height)
        .map(|dy| {
            let p = BlockPos::new(8, FLOOR + 10 + dy, 8);
            y.set(p, sand);
            (p, sand)
        })
        .collect();
    let key = drop(&mut y, &cells);
    for &(p, _) in &cells {
        assert_eq!(y.block(p.x, p.y, p.z), AIR);
    }
    assert_eq!(y.spaces.get(key).unwrap().cells().len(), height as usize);

    let (parked, lost, ground, split) = settle_all(&mut y, 100);
    assert!(y.fleet.is_empty(), "剩余姿态={:?}", y.fleet.pose(key));
    assert_eq!((parked, lost, ground, split), (1, 0, 0, 0));
    for dy in 1..=height {
        assert_eq!(y.block(8, FLOOR + dy, 8), sand, "dy={dy} 缺失");
    }
}

#[test]
fn blocked_landing_turns_into_lost() {
    let mut y = Yard::new();
    let sand = sand_block(&mut y);
    let torch = y.id("base:torch");
    // 在落点及四周摆满非实心的火把：沙块照常落到草地停稳，但 clear_wrecks 无空位放回。
    for dx in -1..=1 {
        for dz in -1..=1 {
            for dy in 1..=4 {
                y.set(BlockPos::new(2 + dx, FLOOR + dy, 2 + dz), torch);
            }
        }
    }
    let start = BlockPos::new(2, FLOOR + 5, 2);
    y.set(start, sand);
    let key = drop(&mut y, &[(start, sand)]);
    for _ in 0..50 {
        y.run(0.1);
        if y.fleet.wrecks().contains(&key) {
            break;
        }
    }
    assert!(y.fleet.wrecks().contains(&key));
    let cleared = y
        .fleet
        .clear_wrecks(&mut y.world, &mut y.spaces, &y.catalog, &free_air);
    assert!(cleared.parked.is_empty());
    assert_eq!(cleared.lost.len(), 1);
    assert_eq!(cleared.lost[0].block, sand);
    assert!(y.fleet.is_empty() && y.spaces.get(key).is_none());
}

#[test]
fn non_vertical_gravity_and_ring_deck_pull_along_local_down() {
    let mut y = Yard::new();
    let sand = sand_block(&mut y);
    let stone = y.id("base:stone");
    for dy in 0..6 {
        for dz in -2..=2 {
            y.set(BlockPos::new(12, FLOOR + 10 + dy, 5 + dz), stone);
        }
    }
    let start = BlockPos::new(4, FLOOR + 12, 5);
    y.set(start, sand);
    y.fleet
        .set_gravity_field(UniformGravity::with_accel([9.8, 0.0, 0.0]).unwrap());
    let key = drop(&mut y, &[(start, sand)]);
    y.run(0.5);
    let mid = y.fleet.pose(key).unwrap().at;
    assert!(
        mid[0] > 4.8 && (mid[1] - f64::from(start.y)).abs() < 0.05,
        "{mid:?}"
    );
    let (parked, lost, _, _) = settle_all(&mut y, 80);
    assert!(y.fleet.is_empty());
    assert_eq!((parked, lost), (1, 0));
    assert_eq!(y.block(11, FLOOR + 12, 5), sand);

    let mut yr = Yard::new();
    let sand = sand_block(&mut yr);
    let start = BlockPos::new(28, FLOOR + 15, 0);
    yr.set(start, sand);
    yr.fleet
        .set_gravity_field(UniformGravity::with_accel([9.8, 0.0, 0.0]).unwrap());
    yr.fleet
        .set_ring_decks(vec![RingDeck::with_effective_material(
            Pose {
                at: [0.0, f64::from(FLOOR + 15), 0.0],
                turn: Quat::IDENTITY,
                velocity: [0.0; 3],
                spin: [0.0, 0.0, 0.2],
            },
            30.0,
            10.0,
            6.0,
            MaterialId("test:ring_sand".into()),
            MaterialDef {
                static_friction: 0.5,
                kinetic_friction: 0.4,
                restitution: 0.0,
            },
        )]);
    drop(&mut yr, &[(start, sand)]);
    let touched = (0..80).any(|_| {
        yr.run(0.02);
        !yr.fleet.last_deck_contacts().is_empty()
    });
    assert!(touched, "径向下落的沙块应接触大环内甲板");
}

#[test]
fn respects_loose_most_validation_and_save_round_trip() {
    let mut y = Yard::new();
    let sand = sand_block(&mut y);
    assert_eq!(
        y.fleet.loose(&mut y.world, &mut y.spaces, &y.catalog, &[]),
        Err(Stop::Empty)
    );
    let too_many: Vec<_> = (0..=MOST as i32)
        .map(|i| (BlockPos::new(i, FLOOR + 10, 0), sand))
        .collect();
    assert_eq!(
        y.fleet
            .loose(&mut y.world, &mut y.spaces, &y.catalog, &too_many),
        Err(Stop::TooMany)
    );
    let far = BlockPos::new(ChunkPos::new(99, 0, 99).origin().x, FLOOR + 5, 0);
    assert_eq!(
        y.fleet
            .loose(&mut y.world, &mut y.spaces, &y.catalog, &[(far, sand)]),
        Err(Stop::Unloaded(far))
    );

    let mut keys = Vec::new();
    for i in 0..LOOSE_MOST {
        let p = BlockPos::new(
            (i as i32 % 16) * 2 - 16,
            FLOOR + 10,
            (i as i32 / 16) * 2 - 8,
        );
        y.set(p, sand);
        keys.push(drop(&mut y, &[(p, sand)]));
    }
    let extra = BlockPos::new(20, FLOOR + 10, 20);
    y.set(extra, sand);
    assert_eq!(
        y.fleet
            .loose(&mut y.world, &mut y.spaces, &y.catalog, &[(extra, sand)]),
        Err(Stop::Busy)
    );
    assert_eq!(y.block(extra.x, extra.y, extra.z), sand);

    // 读档后仍保持无核心下落体标记（锁转动、不自碎）。
    let mut ys = Yard::new();
    let sand_s = sand_block(&mut ys);
    let col: Vec<_> = (0..6)
        .map(|dy| {
            let p = BlockPos::new(0, FLOOR + 12 + dy, 25);
            ys.set(p, sand_s);
            (p, sand_s)
        })
        .collect();
    drop(&mut ys, &col);
    ys.run(0.1);
    ys.fleet.write_notes(&mut ys.spaces);
    let mut shelf = common::Shelf::default();
    let mut ledger = Default::default();
    ys.spaces
        .save(&mut shelf, &mut ledger, &ys.registry)
        .unwrap();
    let (spaces, _, missing) = Spaces::load(&mut shelf, &ys.registry).unwrap();
    assert!(missing.is_empty());
    ys.spaces = spaces;
    ys.fleet = common::fleet();
    assert!(ys.fleet.restore(&ys.spaces, &ys.catalog).is_empty());
    let (parked, lost, ground, split) = settle_all(&mut ys, 100);
    assert!(ys.fleet.is_empty());
    assert_eq!((parked, lost, ground, split), (1, 0, 0, 0));
    for dy in 1..=6 {
        assert_eq!(ys.block(0, FLOOR + dy, 25), sand_s);
    }
}
