//! 参数化几何完备性、风化确定性、`late_terrain` 叠加与安全兜底测试。

use mw_sites::{
    apply_safety_to_chunk, arch_curve_y, arch_height, rasterize_piece, ring_points,
    spiral_stair_steps, weather_ops, AgeProfile, Axis2, BlockPalette, ChunkOp, Dir4, ExclusionSet,
    LateCavePalette, MatToken, Pass, Piece, Rect2, RoofStyle, ShapeGrammar, SiteStage, WeatherCtx,
};
use mw_world::{BlockDef, BlockId, BlockRegistry, ChunkPos, Coord, Registry};
use mw_worldgen::biome::Biome;
use mw_worldgen::hash::hash2;
use mw_worldgen::{digest, ChunkAccess, Palette, Slab, WorldGen};
use std::collections::{BTreeMap, BTreeSet};

fn make_palette() -> (Registry, BlockPalette) {
    let mut reg = Registry::new();
    let base = Palette::register(&mut reg).unwrap();
    let bp = BlockPalette::from_lookup(&base, |n| reg.lookup(n));
    (reg, bp)
}

#[test]
fn cantilever_arch_ring_spiral_stair_and_roofs_are_complete() {
    let mut g = ShapeGrammar::new(Rect2::new(-2, -2, 2, 2), 4);
    g.extrude_y(4, MatToken::WallPrimary, MatToken::Trim)
        .cantilever(Dir4::East, 4, 4, MatToken::Floor, MatToken::Beam)
        .inset(1, 1)
        .flare(1, 1)
        .buttress(2, 3, 2, MatToken::WallAccent)
        .roof(RoofStyle::Battlement, MatToken::Roof);
    let pieces = g.finish();
    let mut solid = BTreeSet::new();
    for p in &pieces {
        if let Piece::Cuboid { min, max, .. } = *p {
            for y in min[1]..=max[1] {
                for z in min[2]..=max[2] {
                    for x in min[0]..=max[0] {
                        solid.insert([x, y, z]);
                    }
                }
            }
        }
    }
    for x in 3..=6 {
        let supported = solid.contains(&[x, 7, 0]) || solid.contains(&[x - 1, 8, 0]);
        assert!(supported, "悬臂块 ({x}, 8, 0) 缺乏支撑");
    }
    for s in 1..=3 {
        assert!(
            solid.contains(&[2 + (4 - s), 8 - s, 0]),
            "缺少牛腿托架 s={s}"
        );
    }

    for span in [7i64, 8, 12, 13] {
        for i in 0..span {
            assert_eq!(
                arch_curve_y(i, span, 6),
                arch_curve_y(span - 1 - i, span, 6)
            );
        }
    }
    assert_eq!(arch_height(0, i64::MAX / 2, 100), 100);
    assert_eq!(arch_height(1i64 << 60, 1i64 << 61, 100), 75);
    assert_eq!(arch_height(i64::MAX / 4, i64::MAX / 2, 100), 76);
    assert_eq!(arch_height(i64::MAX / 2, i64::MAX / 2, 100), 0);

    for oct in [false, true] {
        let pts: BTreeSet<[i16; 2]> = ring_points(5, 2, oct).into_iter().collect();
        assert!(!pts.is_empty());
        for &[dx, dz] in &pts {
            assert!(pts.contains(&[-dx, dz]) && pts.contains(&[dx, -dz]));
        }
    }
    // 薄壁圆环 thickness=1 在 r=2..=6 下必须连续闭合（>= 8 点且无对角断口）。
    for r in 2i16..=6 {
        let pts: BTreeSet<[i16; 2]> = ring_points(r, 1, false).into_iter().collect();
        assert!(pts.len() >= 8, "r={r} 圆环退化为 {} 点", pts.len());
        for &[dx, dz] in &pts {
            let has_nbr = (-1..=1).any(|ox| {
                (-1..=1).any(|oz| (ox != 0 || oz != 0) && pts.contains(&[dx + ox, dz + oz]))
            });
            assert!(has_nbr, "r={r} 圆环点 ({dx},{dz}) 孤立");
        }
    }
    assert_eq!(ring_points(0, 1, false), vec![[0, 0]]);

    // Dome 顶点 (0, by + r, 0) 必须实心封口，无顶洞。
    let (_, bp) = make_palette();
    let mut dg = ShapeGrammar::new(Rect2::new(-3, -3, 3, 3), 5);
    dg.roof(RoofStyle::Dome, MatToken::Roof);
    let mut dome_ops = Vec::new();
    for p in dg.finish() {
        rasterize_piece([0, 60, 0], Biome::Meadow, &p, &bp, &mut dome_ops);
    }
    assert!(
        dome_ops.iter().any(|o| o.world == [0, 68, 0]),
        "Dome 顶点 (0, 68, 0) 缺失封口"
    );

    let steps = spiral_stair_steps([0, 2, 0], 1, 3, 18);
    let mut by_y: BTreeMap<i16, Vec<[i16; 2]>> = BTreeMap::new();
    for [x, y, z] in steps {
        by_y.entry(y).or_default().push([x, z]);
    }
    assert_eq!(by_y.len(), 17);
    for y in 2..18 {
        let (a, b) = (by_y[&y][0], by_y[&(y + 1)][0]);
        assert_eq!((a[0] - b[0]).abs() + (a[1] - b[1]).abs(), 1);
    }

    for style in [
        RoofStyle::Pitched(Axis2::X),
        RoofStyle::Hip,
        RoofStyle::Dome,
        RoofStyle::Battlement,
        RoofStyle::Fractured(42),
    ] {
        let mut rg = ShapeGrammar::new(Rect2::new(-3, -3, 3, 3), 5);
        rg.roof(style, MatToken::Roof);
        assert!(!rg.finish().is_empty());
    }
}

#[test]
fn weathering_determinism_protection_and_late_terrain_overlay() {
    let (mut reg, bp) = make_palette();
    let cave_moss = reg
        .register(BlockDef::solid("base:cave_moss", 900))
        .unwrap();
    let glow_shroom = reg
        .register(BlockDef::solid("base:glow_mushroom", 901))
        .unwrap();
    let cave_crystal = reg
        .register(BlockDef::solid("base:cave_crystal", 902))
        .unwrap();
    let bp_late = bp.clone().with_late_cave(LateCavePalette {
        cave_moss: Some(cave_moss),
        glow_mushroom: Some(glow_shroom),
        cave_crystal: Some(cave_crystal),
        stalagmite: None,
        stalactite: None,
    });

    let mut base_ops = Vec::new();
    let mut protected = BTreeSet::new();
    for (i, &ub) in bp.env.unbreakable.iter().enumerate() {
        base_ops.push(ChunkOp {
            pass: Pass::Shell,
            world: [i as i64, 50, 0],
            block: ub,
        });
    }
    protected.insert([0, 51, 0]);
    base_ops.push(ChunkOp {
        pass: Pass::Fixtures,
        world: [0, 51, 0],
        block: bp.chest,
    });
    let theme = bp.theme(Biome::Wetland);
    for z in 0..8 {
        for x in 0..8 {
            base_ops.push(ChunkOp {
                pass: Pass::Shell,
                world: [x, 50, z + 2],
                block: theme.wall_primary,
            });
        }
    }
    for age in [
        AgeProfile::Intact,
        AgeProfile::LivedIn,
        AgeProfile::Weathered,
        AgeProfile::Ruined,
        AgeProfile::Overgrown,
    ] {
        let ctx = WeatherCtx {
            seed: 77,
            age,
            biome: Biome::Wetland,
            underground: true,
            protected: &protected,
            fire_sources: &[],
        };
        let w_base = weather_ops(&ctx, &base_ops, &bp);
        for op in &w_base {
            assert!(!protected.contains(&op.world));
            assert!(op.world[1] != 50 || op.world[2] != 0);
        }
        if age == AgeProfile::Overgrown {
            let w_late = weather_ops(&ctx, &base_ops, &bp_late);
            assert!(w_late.iter().any(|o| o.block == cave_moss));
            assert!(w_base.iter().all(|o| o.block != cave_moss));
        }
    }

    let positions = vec![
        ChunkPos::new(-2, 4, -2),
        ChunkPos::new(-1, 4, -1),
        ChunkPos::new(0, 4, 0),
        ChunkPos::new(1, 4, 1),
    ];
    let run = |order: &[ChunkPos]| -> BTreeMap<(Coord, Coord, Coord), u64> {
        let mut r = Registry::new();
        let pal = Palette::register(&mut r).unwrap();
        let mut wg = WorldGen::standard(-17, pal.clone());
        let bpal = BlockPalette::from_lookup(&pal, |n| r.lookup(n));
        wg.insert_after(
            "specialty",
            Box::new(SiteStage::new(bpal, ExclusionSet::empty())),
        );
        order
            .iter()
            .map(|&p| ((p.x, p.y, p.z), digest(&wg.chunk(p))))
            .collect()
    };
    let mut rev = positions.clone();
    rev.reverse();
    let mut shuf = positions.clone();
    shuf.sort_by_key(|p| hash2(-17, 0xABCD, i64::from(p.x), i64::from(p.z)));
    let d_fwd = run(&positions);
    assert_eq!(d_fwd, run(&rev));
    assert_eq!(d_fwd, run(&shuf));
}

#[test]
fn negative_coords_no_tear_and_non_flooded_basement_safety() {
    let (_, bp) = make_palette();
    let pieces = [
        Piece::Arch {
            origin: [-4, 0, 0],
            span: 9,
            rise: 4,
            depth: 2,
            axis: Axis2::X,
            token: MatToken::WallPrimary,
        },
        Piece::Ring {
            base: [0, 0, 0],
            radius: 4,
            height: 3,
            thickness: 1,
            token: MatToken::Pillar,
        },
        Piece::Stair {
            from: [0, 0, 0],
            to: [2, 6, 2],
            width: 2,
            spiral: true,
            token: MatToken::Stair,
        },
    ];
    let (mut pos_ops, mut neg_ops) = (Vec::new(), Vec::new());
    for p in &pieces {
        rasterize_piece([32, 64, 32], Biome::Meadow, p, &bp, &mut pos_ops);
        rasterize_piece([-32, 64, -32], Biome::Meadow, p, &bp, &mut neg_ops);
    }
    let norm = |ops: &[ChunkOp], ax: i64, az: i64| -> BTreeSet<([i64; 3], BlockId)> {
        ops.iter()
            .map(|o| ([o.world[0] - ax, o.world[1], o.world[2] - az], o.block))
            .collect()
    };
    assert_eq!(norm(&pos_ops, 32, 32), norm(&neg_ops, -32, -32));

    let mut slab = Slab::new(ChunkPos::new(0, 2, 0), bp.air);
    slab.set(2, 36, 2, bp.env.water);
    slab.set(3, 36, 2, bp.env.lava);
    slab.set(4, 36, 2, bp.env.sand);
    slab.set(5, 36, 2, bp.env.gravel);
    slab.set(6, 36, 2, bp.env.unbreakable[0]);
    let bounds = [[0, 32, 0], [15, 47, 15]];
    apply_safety_to_chunk(&mut slab, &bp, bounds, false, false);
    assert_eq!(slab.get(2, 36, 2), Some(bp.env.deep_stone));
    assert_eq!(slab.get(3, 36, 2), Some(bp.env.deep_stone));
    assert_eq!(slab.get(4, 36, 2), Some(bp.env.sandstone));
    assert_eq!(slab.get(5, 36, 2), Some(bp.env.stone));
    assert_eq!(slab.get(6, 36, 2), Some(bp.env.unbreakable[0]));

    let mut trap = Slab::new(ChunkPos::new(0, 2, 0), bp.air);
    trap.set(4, 36, 2, bp.env.sand);
    apply_safety_to_chunk(&mut trap, &bp, bounds, true, false);
    assert_eq!(trap.get(4, 36, 2), Some(bp.env.sand));
}
