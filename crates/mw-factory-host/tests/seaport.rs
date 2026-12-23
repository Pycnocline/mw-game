//! 整座港口走工厂宿主：货从一头的调度台进，从另一头出；没电、改号、存档和联机命令。

mod hall_kit;

use hall_kit::Hall;
use mw_factory_host::{lane_item, DockStall, FactoryView, Motion};
use mw_mod_factory::{FactoryRead, FactoryStage, Kind};
use mw_runtime::action::Stage;
use mw_save::DirStore;
use mw_world::{BlockPos, Chunk, ChunkPos, AIR, CHUNK_SIZE};

/// 两座调度台，相距 160 格。
const HOME: BlockPos = BlockPos::new(8, 8, 8);
const FAR: BlockPos = BlockPos::new(168, 8, 8);

struct Port(Hall);

impl Port {
    fn open(store: Option<&mut DirStore>) -> Self {
        let mut hall = Hall::open(store);
        for x in -3..=FAR.x / CHUNK_SIZE + 3 {
            for (y, z) in (0..3).flat_map(|y| (-3..=4).map(move |z| (y, z))) {
                hall.world
                    .insert_chunk(ChunkPos::new(x, y, z), Chunk::filled(AIR));
            }
        }
        Self(hall)
    }

    /// 一座码头：调度台、贴着它的线缆和电源，水边一台岸桥。
    fn dock(&mut self, desk: BlockPos) {
        // 对岸那座转半圈放：调度台朝哪边都要认得。
        let facing = if desk == FAR { ":south" } else { "" };
        self.0.put(desk, &format!("dock_office_t4{facing}"));
        self.0.put(desk.offset([1, 0, 0]), "cable_t4");
        self.0.put(desk.offset([2, 0, 0]), "creative_source");
        self.0.put(crane(desk), "quay_crane_t4");
        self.0.put(crane(desk).offset([0, -2, 28]), "water");
    }

    fn both(route: u16) -> Self {
        let mut p = Self::open(None);
        for desk in [HOME, FAR] {
            p.dock(desk);
        }
        p.0.run(50);
        for desk in [HOME, FAR] {
            assert!(p.0.state.set_dock_route(desk, route));
        }
        p.0.run(100);
        p
    }

    fn give(&mut self, n: u32) {
        let iron = self.0.item("iron_plate");
        let put = |m: &mut mw_machine::Machine| m.input.insert(iron, n);
        assert_eq!(self.0.state.industry.with_machine(HOME, put), Some(n));
    }

    fn stall(&self, desk: BlockPos) -> Option<DockStall> {
        self.0.state.dock_view(desk).unwrap().stall
    }
}

/// 这座调度台旁边的岸桥。
fn crane(desk: BlockPos) -> BlockPos {
    desk.offset([4, 0, 12])
}

fn stage(pos: BlockPos, item: &str) -> FactoryStage {
    let mut bytes = vec![1, 1, 0, 0, 0, Kind::Configure.code()];
    for v in [pos.x, pos.y, pos.z] {
        bytes.extend(v.to_le_bytes());
    }
    bytes.extend((item.len() as u16).to_le_bytes());
    bytes.extend(item.as_bytes());
    bytes.extend(1u32.to_le_bytes());
    FactoryStage::decode(&bytes).unwrap()
}

#[test]
fn cargo_put_in_at_one_dock_comes_out_at_the_other() {
    let mut p = Port::open(None);
    p.dock(HOME);
    p.dock(FAR);
    p.0.run(50);
    assert_eq!(p.stall(HOME), Some(DockStall::NoRoute));
    for desk in [HOME, FAR] {
        let set = p.0.state.apply_stage(&stage(desk, &lane_item(7)));
        assert_eq!(set, Ok(vec![1]));
    }
    p.0.run(100);
    assert_eq!(p.stall(HOME), None);
    p.give(100);
    p.0.run(500);
    assert_eq!(p.0.state.motion(crane(HOME)), Motion::Run);
    assert_eq!(p.0.output(FAR, "iron_plate"), 0);
    // 装两箱 8 秒，等 20 秒没有新货开船，160 格走 10 秒，再卸 8 秒。
    p.0.run(48_000);
    assert_eq!(p.0.output(FAR, "iron_plate"), 100);
    assert_eq!(p.0.output(HOME, "iron_plate"), 0);
    assert_eq!(p.0.state.motion(crane(HOME)), Motion::Idle);
}

#[test]
fn only_a_dock_office_takes_a_route_number() {
    let mut p = Port::both(1);
    let view = FactoryView::new(&p.0.state, 0);
    let ok = |at: BlockPos, item: &str| view.configurable([at.x, at.y, at.z], item);
    assert!(ok(HOME, &lane_item(999)));
    assert!(!ok(HOME, &lane_item(1000)));
    assert!(!ok(HOME, "lane:x"));
    assert!(!ok(crane(HOME), &lane_item(3)));
    let wrong = stage(crane(HOME), &lane_item(3));
    assert!(p.0.state.apply_stage(&wrong).is_err());
    // 调度台不当普通机器开窗。
    assert!(p.0.state.machine_window(HOME, 0).is_none());
}

#[test]
fn a_dock_without_power_says_so() {
    let mut p = Port::both(2);
    p.0.world.set_block(HOME.offset([1, 0, 0]), AIR);
    p.0.run(100);
    assert_eq!(p.stall(HOME), Some(DockStall::Power));
    assert_eq!(p.stall(FAR), None);
}

#[test]
fn a_saved_port_carries_on_with_the_ship_at_sea() {
    let dir = std::env::temp_dir().join(format!("mw-seaport-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut p = Port::both(5);
    p.give(64);
    p.0.run(28_000);
    let at_sea = p.0.state.dock_view(HOME).unwrap();
    assert!(at_sea.voyage.as_ref().unwrap().left_ms.is_some());
    let mut store = DirStore::create(&dir, &p.0.reg, Default::default()).unwrap();
    assert!(p.0.state.save_domains(&mut store).is_empty());

    let now = p.0.state.industry.now_ms();
    let mut again = Port::open(Some(&mut store));
    again.0.state.align(now, &mut store).unwrap();
    assert_eq!(again.0.state.dock_view(HOME), Some(at_sea));
    let _ = std::fs::remove_dir_all(&dir);
}
