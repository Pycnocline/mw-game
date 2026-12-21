//! 试验地块格布局与生成阶段。期望值取自 tools/worldgen_oracle.py 生成的固件。

use mw_ruins::world_pocket_plots::PlotBlock;
use mw_ruins::{
    plot_layout_block, plot_min, plot_worldgen, spiral_cell, PlotBlocks, PlotStage, PLOT_CAPACITY,
};
use mw_world::{BlockId, ChunkPos, LocalPos, Registry};
use mw_worldgen::Palette;
use serde_json::Value;
use std::collections::BTreeSet;

fn fixture() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/worldgen/late-placement-v1.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn spiral_and_blocks_match_the_reference() {
    let f = fixture();
    for c in f["plots"]["spiral"].as_array().unwrap() {
        let v: Vec<i64> = serde_json::from_value(c.clone()).unwrap();
        assert_eq!(spiral_cell(v[0] as u32), Some((v[1], v[2])), "{c}");
    }
    for c in f["plots"]["blocks"].as_array().unwrap() {
        let pos = [0, 1, 2].map(|i| c[i].as_i64().unwrap());
        let got = plot_layout_block(pos).map(|b| match b {
            PlotBlock::Boundary => "boundary",
            PlotBlock::VoidFill => "void_fill",
            PlotBlock::Open => "open",
            PlotBlock::Floor => "floor",
        });
        assert_eq!(got, c[3].as_str(), "{c}");
    }
}

#[test]
fn spiral_fills_the_whole_range_exactly_once() {
    let mut seen = BTreeSet::new();
    for n in 0..PLOT_CAPACITY {
        let (i, j) = spiral_cell(n).unwrap();
        assert!(plot_min(i, j).is_some(), "{n}");
        assert!(seen.insert((i, j)), "{n}");
    }
    assert_eq!(seen.len(), 256 * 256);
    assert_eq!(spiral_cell(PLOT_CAPACITY), None);
}

#[test]
fn stage_writes_exactly_the_layout() {
    let mut blocks = Registry::new();
    let palette = Palette::register(&mut blocks).unwrap();
    let ids = PlotBlocks {
        boundary: BlockId(900),
        void_fill: BlockId(901),
    };
    let world = plot_worldgen(1, palette, PlotStage { blocks: ids });
    let mut written = 0;
    for pos in [
        (1, 3, 1),
        (2, 4, 6),
        (6, 7, 2),
        (-1, 4, -1),
        (1, 8, 1),
        (0, 0, 0),
    ] {
        let pos = ChunkPos::new(pos.0, pos.1, pos.2);
        let chunk = world.chunk(pos);
        for i in 0..16u8 {
            for j in 0..16u8 {
                for k in 0..16u8 {
                    let at = [
                        i64::from(pos.x * 16) + i64::from(i),
                        i64::from(pos.y * 16) + i64::from(j),
                        i64::from(pos.z * 16) + i64::from(k),
                    ];
                    let want = match plot_layout_block(at) {
                        Some(PlotBlock::Boundary) => ids.boundary,
                        Some(PlotBlock::VoidFill) => ids.void_fill,
                        _ => mw_world::AIR,
                    };
                    assert_eq!(chunk.get(LocalPos::new(i, j, k)), want, "{at:?}");
                    written += usize::from(want != mw_world::AIR);
                }
            }
        }
    }
    assert!(written > 500, "{written}");
}
