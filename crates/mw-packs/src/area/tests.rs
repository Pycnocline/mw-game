//! 期望值手算：一型每块耗能 10、每秒 20 块；一级电池 2000。

use super::*;
use mw_items::{Catalog, ItemStack};
use std::collections::BTreeMap;

const STONE: BlockId = BlockId(1);
const WALL: BlockId = BlockId(2);

struct Grid {
    cells: BTreeMap<Cell, BlockId>,
    stone: ItemId,
}

impl AreaWorld for Grid {
    fn block(&self, c: Cell) -> Option<BlockId> {
        Some(self.cells.get(&c).copied().unwrap_or(AIR))
    }
    fn set(&mut self, c: Cell, b: BlockId) {
        self.cells.insert(c, b);
    }
    fn movable(&self, _: Cell, b: BlockId) -> Option<ItemId> {
        self.placeable(b)
    }
    fn placeable(&self, b: BlockId) -> Option<ItemId> {
        (b == STONE).then_some(self.stone)
    }
    fn block_of(&self, i: ItemId) -> Option<BlockId> {
        (i == self.stone).then_some(STONE)
    }
}

fn setup() -> (ItemRegistry, Grid, PlayerInv) {
    let mut c = Catalog::default();
    let row = |k: &str| {
        format!(r#"{{"key":"{k}","name":"{k}","category":"material","max_stack":64,"color":0}}"#)
    };
    let rows = [row("stone"), row("cell_t1"), row("cell_t1_empty")].join(",");
    c.append(&format!(r#"{{"items":[{rows}]}}"#), r#"{"recipes":[]}"#)
        .unwrap();
    let (items, _) = c.build().unwrap();
    let grid = Grid {
        cells: BTreeMap::new(),
        stone: items.id("stone").unwrap(),
    };
    (items, grid, PlayerInv::new())
}

fn give(inv: &mut PlayerInv, items: &ItemRegistry, key: &str, n: u32) {
    let id = items.id(key).unwrap();
    inv.inv.insert(items, ItemStack::new(id, n));
}

fn count(inv: &PlayerInv, items: &ItemRegistry, key: &str) -> u32 {
    inv.inv.count(items.id(key).unwrap())
}

const BOX: [Cell; 2] = [[0, 0, 0], [3, 1, 1]];

#[test]
fn fill_clear_and_undo_move_items_and_charge() {
    let (items, mut world, mut inv) = setup();
    give(&mut inv, &items, "stone", 20);
    give(&mut inv, &items, "cell_t1", 2);
    let mut tool = AreaTool::default();
    let stone = world.stone;
    let fill = |tool: &mut AreaTool, now, w: &mut Grid, inv: &mut PlayerInv| {
        tool.run(1, AreaJob::Fill(stone), BOX, now, false, w, inv, &items)
    };
    // 4×2×2 = 16 格：用掉一块电池，2000 - 160 = 1840；工时 16/20 秒 = 800 毫秒。
    let r = fill(&mut tool, 0, &mut world, &mut inv).unwrap();
    assert_eq!((r.changed, r.energy_used, r.elapsed_ms), (16, 160, 800));
    assert_eq!(tool.charge(), 1840);
    assert_eq!(count(&inv, &items, "stone"), 4);
    assert_eq!(count(&inv, &items, "cell_t1"), 1);
    assert_eq!(count(&inv, &items, "cell_t1_empty"), 1);
    assert_eq!(
        fill(&mut tool, 799, &mut world, &mut inv),
        Err(AreaError::Busy(1))
    );
    let r = tool
        .run(
            1,
            AreaJob::Clear,
            BOX,
            800,
            false,
            &mut world,
            &mut inv,
            &items,
        )
        .unwrap();
    assert_eq!((r.changed, tool.charge()), (16, 1680));
    assert_eq!(count(&inv, &items, "stone"), 20);
    let mut back = AreaTool::decode(&tool.encode()).unwrap();
    assert_eq!(back.charge(), 1680);
    assert_eq!(back.undo(false, &mut world, &mut inv, &items), Ok(16));
    assert_eq!(world.block([3, 1, 1]), Some(STONE));
    assert_eq!(count(&inv, &items, "stone"), 4);
}

#[test]
fn refuses_fixed_cells_and_oversize_without_changes() {
    let (items, mut world, mut inv) = setup();
    give(&mut inv, &items, "cell_t1", 1);
    world.set([1, 0, 0], WALL);
    let mut tool = AreaTool::default();
    let r = tool.run(
        1,
        AreaJob::Clear,
        BOX,
        0,
        false,
        &mut world,
        &mut inv,
        &items,
    );
    assert_eq!(r, Err(AreaError::Fixed(1)));
    let long = [[0, 0, 0], [16, 0, 0]];
    let r = tool.run(
        1,
        AreaJob::Clear,
        long,
        0,
        false,
        &mut world,
        &mut inv,
        &items,
    );
    assert_eq!(r, Err(AreaError::TooBig(16)));
    assert_eq!(world.block([1, 0, 0]), Some(WALL));
    assert_eq!(count(&inv, &items, "cell_t1"), 1);
}

#[test]
fn stops_where_the_stock_runs_out() {
    let (items, mut world, mut inv) = setup();
    give(&mut inv, &items, "stone", 5);
    give(&mut inv, &items, "cell_t1", 1);
    let stone = world.stone;
    let r = AreaTool::default()
        .run(
            1,
            AreaJob::Fill(stone),
            BOX,
            0,
            false,
            &mut world,
            &mut inv,
            &items,
        )
        .unwrap();
    assert_eq!(r.changed, 5);
    assert_eq!(r.stop, Some(AreaStop::Stock { missing: 11 }));
}

#[test]
fn journal_deltas_rebuild_the_same_ledger() {
    let (items, mut world, mut inv) = setup();
    give(&mut inv, &items, "stone", 16);
    give(&mut inv, &items, "cell_t1", 1);
    let stone = world.stone;
    let mut live = AreaTool::default();
    let mut replayed = AreaTool::default();
    live.run(
        1,
        AreaJob::Fill(stone),
        BOX,
        0,
        false,
        &mut world,
        &mut inv,
        &items,
    )
    .unwrap();
    // 电量 8 字节、种类与型号 2 字节、件数 4 字节，16 格每格 20 字节。
    let ran = live.delta(Some(1));
    assert_eq!(ran.len(), 8 + 2 + 4 + 16 * 20);
    replayed.redo(&ran, 0).unwrap();
    assert_eq!(replayed.encode(), live.encode());
    live.undo(false, &mut world, &mut inv, &items).unwrap();
    replayed.redo(&live.delta(None), 0).unwrap();
    assert_eq!(replayed.encode(), live.encode());
    assert_eq!(replayed.charge(), 1840);
    assert!(replayed.redo(&ran[..30], 0).is_err());
}
