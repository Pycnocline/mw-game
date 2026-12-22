//! 跨区块设备有一部分或全部区块不在场时，存量、缓冲、订单和进度都不丢也不重复（#1888）。
//! 这里逐条走已知会丢东西的场景；随机装卸与重启见 `structures_away_random.rs`。
mod away_kit;

use away_kit::*;
use mw_world::{BlockPos, ChunkPos, AIR};

const EAST: ChunkPos = ChunkPos::new(1, 0, 0);
const FAR_EAST: ChunkPos = ChunkPos::new(2, 0, 0);

fn both(test: impl Fn(Site)) {
    for single_player in [false, true] {
        let mut s = Site::open(single_player, None);
        s.build();
        s.state.advance(50).unwrap();
        s.supply();
        test(s);
    }
}

/// 旁边放一块不相干的石头再收回，逼着附近的结构重查。
fn nudge(s: &mut Site, at: BlockPos) {
    let shell = s.id("shell_t1");
    for block in [shell, AIR] {
        s.world.set_block(at, block);
        assert!(s.flush().is_empty());
    }
}

#[test]
fn an_array_keeps_its_whole_charge_while_half_of_it_is_away() {
    both(|mut s| {
        let port = ARRAY.offset([0, 0, 1]);
        let full = s.stored(port).unwrap();
        s.unload(EAST);
        assert!(s.flush().is_empty());
        nudge(&mut s, BlockPos::new(8, 1, 14));
        assert_eq!(s.stored(port), Some(full), "仍在电网里，整份存量");
        s.load(EAST);
        assert!(s.flush().is_empty());
        assert_eq!(s.stored(port), Some(full));
    });
}

#[test]
fn a_smelter_keeps_its_order_and_still_needs_coolant_while_its_ports_are_away() {
    both(|mut s| {
        let row = |s: &Site| {
            let rows = s.state.thermal.snapshot().0;
            rows.into_iter().find(|r| r.pos == SMELTER).unwrap()
        };
        let coolant = |s: &Site| {
            let read = |m: &mw_machine::Machine| m.tanks_in[0].read().unwrap().amount();
            s.state
                .industry
                .read_machine(SMELTER.offset([0, 1, 0]), read)
                .unwrap()
        };
        s.order(3);
        // 开工那一刻就扣冷却液，所以把在制的也算进去。
        let paid = |s: &Site| coolant(s) + 10 * (row(s).delivered as u32 + row(s).loaded as u32);
        let before = paid(&s);
        assert!(row(&s).queued + row(&s).loaded >= 3 && before >= 100);
        s.unload(EAST);
        s.unload(FAR_EAST);
        assert!(s.flush().is_empty());
        // 有别的设备区块出入，全部设备都会重新接线一遍。
        s.unload(ChunkPos::new(0, 0, 0));
        s.flush();
        s.load(ChunkPos::new(0, 0, 0));
        assert!(s.flush().is_empty(), "在制与排队的物料不能掉出来");
        for _ in 0..240 {
            s.state.advance(250).unwrap();
            assert!(s.flush().is_empty());
        }
        let made = row(&s).delivered;
        assert!(made >= 3, "区块不在场也照样完成订单：{made}");
        assert_eq!(paid(&s), before, "每批照扣冷却液");
    });
}

#[test]
fn plants_keep_their_energy_when_the_controller_or_the_chimney_is_away() {
    both(|mut s| {
        for _ in 0..20 {
            s.state.advance(100).unwrap();
        }
        let port = BURNER.offset([1, 0, 1]);
        for gone in [BURNER.chunk(), BURNER.offset([0, 4, 2]).chunk()] {
            let held = s.fuel(port).unwrap();
            assert!(held > 0);
            s.unload(gone);
            assert!(s.flush().is_empty());
            s.unload(ChunkPos::new(0, 1, 2));
            s.flush();
            s.load(ChunkPos::new(0, 1, 2));
            assert!(s.flush().is_empty());
            nudge(&mut s, BlockPos::new(BURNER.x, 14, 14));
            assert_eq!(s.fuel(port), Some(held));
            s.load(gone);
            assert!(s.flush().is_empty());
            assert_eq!(s.fuel(port), Some(held));
        }
    });
}

/// 区块带着改过的内容回来：以真实方块为准，不能靠记忆继续算成形。
#[test]
fn a_chunk_that_comes_back_changed_is_judged_by_what_is_really_there() {
    both(|mut s| {
        let port = ARRAY.offset([0, 0, 1]);
        let full = s.stored(port).unwrap();
        s.unload(EAST);
        s.flush();
        let whole = s.away.remove(&EAST).unwrap();
        let mut holed = whole.clone();
        let cell = s.id("array_cell_t3");
        holed.remap_blocks(|b| if b == cell { AIR } else { b });
        s.world.insert_chunk(EAST, holed);
        s.flush();
        assert!(!s.state.structures.formed(ARRAY));
        assert_eq!(s.stored(port), None);
        // 补回来，停放的存量原数接上。
        s.world.set_block(ARRAY.offset([2, 0, 0]), cell);
        s.flush();
        assert_eq!(s.stored(port), Some(full));
    });
}

/// 在场的部分被拆，设备照常散架；修好后不必等另一半回来。
#[test]
fn breaking_a_loaded_part_still_breaks_the_structure_and_repairing_restores_it() {
    both(|mut s| {
        let port = ARRAY.offset([0, 0, 1]);
        let full = s.stored(port).unwrap();
        s.unload(EAST);
        s.flush();
        let (at, shell) = (ARRAY.offset([0, 1, 0]), s.id("structure_shell_t3"));
        s.world.set_block(at, AIR);
        s.flush();
        assert_eq!(s.stored(port), None);
        s.world.set_block(at, shell);
        s.flush();
        assert_eq!(s.stored(port), Some(full));
    });
}

/// 半高的塔，上面的空位在从没改过、所以没存的区块里：重启后不等那个区块，马上接回电网。
#[test]
fn a_tower_reaching_into_an_unsaved_chunk_is_back_on_the_grid_after_a_restart() {
    both(|mut s| {
        let port = TOWER.offset([0, -1, 0]);
        // 三层装得下的量，拆层不会触发超容停机。
        let held = 5_000_000_000_000;
        let f = &mut s.state.industry.shop.factory;
        let i = f.power.site_store(port).unwrap();
        f.plant.grid_mut().set_stored(i, held);
        for y in 4..=5 {
            s.world.set_block(TOWER.offset([0, y, 0]), AIR);
        }
        s.flush();
        assert_eq!(s.stored(port), Some(held));
        let s = s.restart();
        assert!(s.state.structures.formed(TOWER));
        assert_eq!(s.stored(port), Some(held));
    });
}
