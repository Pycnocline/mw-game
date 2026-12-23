//! 占好几格的整机在车上照常运转：从占位格接电、开窗口，存档重开、转向停车都不丢不多。
#![cfg(feature = "factory")]
#[allow(dead_code)] // 场地工具只用到一部分。
mod cargo_yard;

use cargo_yard::{bare, idle, park, Yard, CORE, FLOOR};
use glam::Vec3;
use mw_world::BlockPos;

/// 三格宽、三格高、两格深，主格在前排正中。
const MILL: &str = "base:crusher_t3";
const HOME: [i32; 3] = [0, 1, -2];
/// 后排的占位格，电缆只挨着它。
const BACK: [i32; 3] = [0, 1, -1];
const WIRE: [i32; 3] = [0, 1, 0];
const CELL: [i32; 3] = [0, 1, 1];
const COAL: u32 = 60;

/// 还没动的料加在做的料，和做好的粉。
fn held(y: &mut Yard, at: BlockPos) -> Option<(u32, u32)> {
    let (coal, dust) = (y.item("coal").0, y.item("powder_coal").0);
    y.game.industry().unwrap().read_machine(at, |unit| {
        let doing = unit.capture().batches.into_iter().flat_map(|b| b.inputs);
        let doing: u32 = doing.filter(|i| i.0 == coal).map(|i| i.1).sum();
        (unit.input.count(coal) + doing, unit.output.count(dust))
    })
}

#[test]
fn a_wide_machine_runs_aboard_from_a_wire_at_its_back() {
    let dir = std::env::temp_dir().join(format!("mw-wide-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut y = Yard::open(&dir, None, Vec3::new(0.5, FLOOR as f32 + 5.0, 16.5));
    bare(&mut y);
    y.set(CORE.offset(HOME), MILL);
    y.set(CORE.offset(WIRE), "base:cable_t3");
    y.set(CORE.offset(CELL), "base:battery_t3");
    y.run(&idle(), 2);
    let above = CORE.offset([0, 2, 0]);
    y.set(above, "base:creative_source");
    y.run(&idle(), 2);
    let factory = &mut y.game.industry().unwrap().shop.factory;
    assert_eq!(factory.set_creative_tier(above, 3), Some(3));
    y.run(&idle(), 120);
    y.set(above, "base:air");
    let coal = y.item("coal").0;
    let shop = y.game.industry().unwrap();
    let put = shop.with_machine(CORE.offset(HOME), |m| m.input.insert(coal, COAL));
    assert_eq!(put, Some(COAL));

    let key = y.game.launch_vehicle(CORE).unwrap();
    y.run(&idle(), 1);
    y.game.leave_vehicle();
    assert_eq!(held(&mut y, CORE.offset(HOME)), None);
    y.hover(key);
    let at = y.use_cell(key, BACK).opened.expect("点占位格也能打开");
    let (left, made) = held(&mut y, at).unwrap();
    assert!(left > 0 && left + made <= COAL * 4, "{left} {made}");
    y.run(&idle(), 60 * 3);
    let (less, more) = held(&mut y, at).unwrap();
    assert!(
        more > made && less < left,
        "车上没转：{left} {made} 到 {less} {more}"
    );

    y.game.save().unwrap();
    let before = held(&mut y, at).unwrap();
    let near = y.game.player().body.pos;
    let Yard { game, inv, .. } = y;
    drop(game);
    let mut y = Yard::open(&dir, Some(inv), near.as_vec3());
    let now = held(&mut y, at).expect("读档后还在车上");
    assert!(now.0 <= before.0 && now.1 >= before.1);
    y.run(&idle(), 60 * 3);
    assert!(held(&mut y, at).unwrap().1 > now.1, "读档后接着转");

    let last = held(&mut y, at).unwrap();
    let core = park(&mut y, key);
    y.run(&idle(), 2);
    let back = held(&mut y, core.offset(BACK)).expect("停车后还是整机");
    assert!(back.0 <= last.0 && back.1 >= last.1);
    y.run(&idle(), 60 * 3);
    assert!(
        held(&mut y, core.offset(HOME)).unwrap().1 > back.1,
        "停车后接着转"
    );
    assert_eq!(y.game.loose_items().count(), 0);
    drop(y);
    let _ = std::fs::remove_dir_all(dir);
}
