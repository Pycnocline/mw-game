//! 叠放、插拔、拆除守恒和存档往返。

use mw_rack::{Catalog, Tier};
use mw_rack_site::{Cabinets, LoadError, Part, Refusal};
use mw_world::{coord, BlockPos};

fn at(y: i32) -> BlockPos {
    BlockPos::new(3, coord(y), -2)
}

fn column(n: i32) -> Cabinets {
    let mut c = Cabinets::new();
    for y in 0..n {
        c.place(at(y));
    }
    c
}

fn part(item: &str) -> Part {
    Part::from_item(item).unwrap()
}

fn shape(c: &Cabinets, y: i32) -> (BlockPos, usize, usize) {
    let v = c.view(at(y)).unwrap();
    (v.base, v.height, v.slots.len())
}

#[test]
fn any_block_opens_the_same_cabinet_and_the_fourth_starts_another() {
    let c = column(4);
    assert_eq!(c.view(at(0)), c.view(at(2)));
    assert_eq!(shape(&c, 2), (at(0), 3, 6));
    assert_eq!(shape(&c, 3), (at(3), 1, 2));
    assert_eq!(c.view(at(4)), None);
}

#[test]
fn removing_a_block_returns_only_its_parts_and_regroups() {
    let mut c = column(3);
    c.insert(at(0), 0, part("rack_unit_index")).unwrap();
    for item in [
        "rack_server",
        "rack_cpu_t2",
        "rack_mem_t3",
        "rack_soft_cache",
    ] {
        c.insert(at(0), 2, part(item)).unwrap();
    }
    c.insert(at(0), 4, part("rack_unit_cache")).unwrap();
    let dropped: Vec<_> = c.remove(at(1)).iter().filter_map(Part::item_name).collect();
    assert_eq!(
        dropped,
        [
            "rack_server",
            "rack_cpu_t2",
            "rack_mem_t3",
            "rack_soft_cache"
        ]
    );
    // 上下两格中间空了，各自成柜，内容跟着方块走。
    assert_eq!(shape(&c, 0), (at(0), 1, 2));
    assert_eq!(c.take(at(2), 0), [part("rack_unit_cache")]);
    assert_eq!(c.take(at(2), 0), []);
}

#[test]
fn insert_rules() {
    let mut c = column(1);
    let p = at(0);
    assert_eq!(c.insert(p, 2, part("rack_server")), Err(Refusal::NoSlot));
    assert_eq!(
        c.insert(p, 0, part("rack_cpu_t1")),
        Err(Refusal::NeedsServer)
    );
    c.insert(p, 0, part("rack_server")).unwrap();
    c.insert(p, 0, part("rack_cpu_t1")).unwrap();
    for item in ["rack_cpu_t3", "rack_server", "rack_unit_index"] {
        assert_eq!(c.insert(p, 0, part(item)), Err(Refusal::Occupied));
    }
    assert_eq!(c.take(p, 0), [Part::Chassis, Part::Cpu(Tier::One)]);
}

#[test]
fn every_builtin_part_has_an_item_and_a_catalog_entry() {
    let catalog = Catalog::builtin();
    let names = Part::item_names();
    assert_eq!(names.len(), 1 + 3 + 3 + 9 + 6);
    for name in &names {
        let p = part(name);
        assert_eq!(p.item_name().as_ref(), Some(name));
        match p {
            Part::Appliance(id) => assert!(catalog.appliance(&id).is_some(), "{id}"),
            Part::Software(id) => assert!(catalog.software(&id).is_some(), "{id}"),
            _ => {}
        }
    }
    assert_eq!(catalog.appliances().count(), 9);
    assert_eq!(catalog.all_software().count(), 6);
    assert_eq!(Part::from_item("base:rack_cpu_t4"), None);
}

#[test]
fn totals_count_each_cabinet_once_and_save_round_trips() {
    let mut c = column(2);
    for item in [
        "rack_server",
        "rack_cpu_t1",
        "rack_mem_t2",
        "rack_soft_scheduler",
    ] {
        c.insert(at(1), 3, part(item)).unwrap();
    }
    let catalog = Catalog::builtin();
    let members = [at(0), at(1)];
    // 订单调度：一档处理器给 8 份算力，二档内存给 4 个调度位。
    let full = c.totals(&catalog, members, |p| p == at(1));
    assert_eq!((full.units, full.slots, full.power), (8, 4, 6 + 8 + 5));
    let half = c.totals(&catalog, members, |_| false);
    assert_eq!((half.units, half.slots, half.power), (4, 2, 19));
    let back = Cabinets::load(&c.save()).unwrap();
    assert_eq!(back, c);
    assert_eq!(Cabinets::load(b"rack 9\n"), Err(LoadError::Version));
    assert_eq!(
        Cabinets::load(b"rack 1\n1 2 3 -\n"),
        Err(LoadError::Line(2))
    );
}
