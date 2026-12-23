//! 大环上的机器和电网：站在环上放得下、发电机经电缆带得动粉碎机，存档重开接着转，
//! 挖掉或拆环时内容不丢不多。
#![cfg(feature = "factory")]
mod kit;
#[allow(dead_code)] // 场地工具只用到一部分。
mod ring_site;

use mw_items::{ItemId, ItemStack};
use mw_mod_drops::{DropLocation, DEFAULT_DIM};
use mw_world::BlockPos;
use ring_site::{click, idle, Site};
use std::path::PathBuf;

const COAL: u32 = 12;

fn folder(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("mw-ring-works-{name}-{}", std::process::id()))
}

/// 从下往上叠一台发电机、一段电缆和一台粉碎机，装好料但还没有燃料。
///
/// 返回三样东西在环上的格子，以及粉碎机的窗口坐标。
fn stack(y: &mut Site) -> ([BlockPos; 3], BlockPos) {
    let cells = ["generator", "cable_t1", "crusher"].map(|name| y.stand_on(name));
    let at = y.run(&click(), 1).opened.expect("粉碎机窗口打开");
    let coal = y.item("coal").0;
    let shop = y.game.industry().unwrap();
    let put = shop.with_machine(at, |unit| unit.input.insert(coal, COAL));
    assert_eq!(put, Some(COAL));
    (cells, at)
}

/// 粉碎机里还剩的料（算上在做的）和做好的粉。
fn held(y: &mut Site, at: BlockPos) -> Option<(u32, u32)> {
    let (coal, dust) = (y.item("coal").0, y.item("powder_coal").0);
    y.game.industry().unwrap().read_machine(at, |unit| {
        let doing = unit.capture().batches.into_iter().flat_map(|b| b.inputs);
        let doing: u32 = doing.filter(|i| i.0 == coal).map(|i| i.1).sum();
        (unit.input.count(coal) + doing, unit.output.count(dust))
    })
}

fn both(y: &Site) -> (u32, u32) {
    let of = |name: &str| -> ItemId { y.item(name) };
    (y.held(of("coal")), y.held(of("powder_coal")))
}

#[test]
fn a_generator_drives_a_crusher_through_a_cable_on_the_ring() {
    let dir = folder("run");
    let mut y = Site::new(&dir);
    let ([_, _, top], at) = stack(&mut y);
    y.run(&idle(), 60 * 5);
    assert_eq!(held(&mut y, at), Some((COAL, 0)), "没有燃料就不转");

    let generator = at.offset([0, -2, 0]);
    let shop = y.game.industry().unwrap();
    assert!(shop.add_fuel(generator, "coal", 4) > 0);
    y.run(&idle(), 60 * 6);
    let (left, made) = held(&mut y, at).unwrap();
    assert!(made > 0, "电从电缆送到了");
    assert_eq!(left + made, COAL);

    // 存档重开：机器还在，内容还在，接着转。
    let mut y = y.reopen(&dir);
    y.aim_at(top);
    assert_eq!(y.run(&click(), 1).opened, Some(at), "读档后还能打开");
    let (l, m) = held(&mut y, at).unwrap();
    assert_eq!(l + m, COAL);
    y.run(&idle(), 60 * 6);
    let (left, more) = held(&mut y, at).unwrap();
    assert!(more > made, "读档后接着粉碎：{made} -> {more}");
    assert_eq!(left + more, COAL);

    // 挖掉粉碎机，里面的全到手，工厂里不再有它。
    y.dig(top);
    assert_eq!(held(&mut y, at), None);
    let (coal, dust) = both(&y);
    assert_eq!(coal + dust, COAL);
    assert!(dust >= more);
    assert_eq!(y.held(y.item("crusher")), 1);
    drop(y);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cutting_the_cable_stops_the_crusher() {
    let dir = folder("cut");
    let mut y = Site::new(&dir);
    let ([_, wire, _], at) = stack(&mut y);
    let shop = y.game.industry().unwrap();
    assert!(shop.add_fuel(at.offset([0, -2, 0]), "coal", 4) > 0);
    y.run(&idle(), 60 * 3);
    assert!(held(&mut y, at).unwrap().1 > 0);
    // 站在最上面，先挖粉碎机才够得着电缆；换成石头以后把粉碎机放回原处。
    y.dig(wire.offset([0, 1, 0]));
    y.dig(wire);
    let base = y.stand_on("stone");
    let again = y.stand_on("crusher");
    assert_eq!((base, again), (wire, wire.offset([0, 1, 0])));
    let coal = y.item("coal").0;
    let shop = y.game.industry().unwrap();
    assert_eq!(
        shop.with_machine(at, |unit| unit.input.insert(coal, COAL)),
        Some(COAL)
    );
    y.run(&idle(), 60 * 5);
    assert_eq!(held(&mut y, at), Some((COAL, 0)), "隔着石头没有电");
    drop(y);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn removing_the_ring_returns_what_its_machines_held() {
    let dir = folder("gone");
    let mut y = Site::new(&dir);
    let (_, at) = stack(&mut y);
    assert_eq!(y.game.clear_rings(), 1);
    y.run(&idle(), 3);
    assert_eq!(held(&mut y, at), None, "机器跟着环一起没了");
    assert_eq!(both(&y), (COAL, 0));
    drop(y);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_full_bag_leaves_the_contents_on_the_ring() {
    let dir = folder("full");
    let mut y = Site::new(&dir);
    let top = y.stand_on("crusher");
    let at = y.run(&click(), 1).opened.expect("粉碎机窗口打开");
    let coal = y.item("coal");
    let shop = y.game.industry().unwrap();
    let put = shop.with_machine(at, |unit| unit.input.insert(coal.0, COAL));
    assert_eq!(put, Some(COAL));
    let junk = ItemStack::new(y.item("stone"), 64);
    for slot in 0..y.inv.inv.slots().len() {
        y.inv.inv.set(slot, Some(junk));
    }
    y.dig(top);
    let here = DropLocation::in_space(DEFAULT_DIM, y.key.0);
    let on_ring = y.game.loose_items_in(&here).filter(|d| d.item == coal.0);
    let kept: u32 = on_ring.map(|d| d.count).sum();
    assert_eq!(kept, COAL, "留在环上，没有掉到主世界去");
    drop(y);
    let _ = std::fs::remove_dir_all(&dir);
}

/// 三格宽、三格高、两格深的整机：放在身前，点哪一格都能开，一格被占就放不下，挖一格整台到手。
#[test]
fn a_wide_machine_goes_down_whole_and_comes_up_whole() {
    let dir = folder("wide");
    let mut y = Site::new(&dir);
    let (mill, coal) = (y.item("crusher_t3"), y.item("coal"));
    let ahead = |y: &mut Site, pitch: f32| y.game.player_mut().look.pitch = pitch;
    let solid = |y: &Site| {
        let feet = y.game.on_space().unwrap().1;
        let [u, s] = [feet.x, feet.z].map(|v| v.floor() as i32);
        let near =
            (-8..=8).flat_map(|x| (0..5).flat_map(move |h| (-8..=8).map(move |z| (x, h, z))));
        let cells = near.map(|(x, h, z)| BlockPos::new(u + x, h, s + z));
        let full = |p: &BlockPos| y.game.space_block(y.key, *p) != Some(mw_world::AIR);
        cells.filter(full).collect::<Vec<_>>()
    };
    y.inv.inv.set(0, Some(ItemStack::new(mill, 2)));
    ahead(&mut y, -0.35);
    y.run(&click(), 1);
    y.run(&idle(), 5);
    let body = solid(&y);
    assert_eq!(body.len(), 18, "整台都放下了");
    assert_eq!(y.inv.inv.count(mill), 1);

    // 贴着机身再放一台，后排会压到刚放的那台。
    ahead(&mut y, -0.5);
    y.run(&click(), 1);
    y.run(&idle(), 5);
    assert_eq!(solid(&y), body, "放不下时一格也不动");
    assert_eq!(y.inv.inv.count(mill), 1);

    // 平视对着的是会动的颚板，不挡人但点得中。
    ahead(&mut y, 0.0);
    let at = y.run(&click(), 1).opened.expect("点机身能打开");
    let shop = y.game.industry().unwrap();
    let put = shop.with_machine(at, |unit| unit.input.insert(coal.0, COAL));
    assert_eq!(put, Some(COAL));
    y.inv.inv.set(0, None);
    let aim = y.game.space_aim().unwrap().cell;
    y.dig(BlockPos::new(aim[0], aim[1], aim[2]));
    assert!(solid(&y).is_empty(), "一格也没留下");
    assert_eq!(held(&mut y, at), None);
    assert_eq!((y.held(mill), y.held(coal)), (1, COAL));
    drop(y);
    let _ = std::fs::remove_dir_all(&dir);
}
