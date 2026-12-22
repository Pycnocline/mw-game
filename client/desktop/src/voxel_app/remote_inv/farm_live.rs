//! 联机农活端到端：3×3 与按住扫过的开垦、播种、收割。真实服务端、真实联机会话，
//! 命令走桌面端自己的映射，由服务端裁决。

mod rig;

use rig::Rig;

/// 3×3 的中心；田是 `x 0..=2, z 0..=2`，玩家就站在田角上，方田里没有互相挡住的瞄准点。
const CENTER: [i32; 2] = [1, 1];
/// 按住扫过的一列。
const ROW: [[i32; 2]; 3] = [[3, 0], [3, 1], [3, 2]];

fn square() -> impl Iterator<Item = [i32; 2]> {
    (-1..=1).flat_map(|dx| (-1..=1).map(move |dz| [CENTER[0] + dx, CENTER[1] + dz]))
}

fn assert_cells(rig: &Rig, cells: &[[i32; 2]], y: i32, block: &str, what: &str) {
    for &[x, z] in cells {
        assert_eq!(
            rig.block([x, y, z]),
            block,
            "{what}：({x}, {y}, {z})；被拒：{:?}",
            rig.refused
        );
    }
}

/// 某一层方块顶面的中点。
fn top([x, z]: [i32; 2], y: f32) -> [f32; 3] {
    [x as f32 + 0.5, y, z as f32 + 0.5]
}

/// 按住右键，准星依次扫过这几格。
fn drag(rig: &mut Rig, cells: &[[i32; 2]], y: f32) {
    rig.aim(top(cells[0], y));
    rig.press(false, true);
    for &cell in &cells[1..] {
        rig.aim_holding(top(cell, y));
    }
    rig.release();
    rig.settle();
}

#[test]
fn sneaking_and_holding_till_plant_and_harvest_online() {
    let mut rig = Rig::open();
    rig.give("wooden_hoe", 1);
    rig.give("seed_wheat", 12);
    let field: Vec<_> = square().collect();

    // 潜行开垦 3×3。
    rig.hold("wooden_hoe");
    rig.aim(top(CENTER, 1.0));
    rig.click(true);
    assert_cells(&rig, &field, 0, "base:farmland", "3×3 开垦");
    // 按住扫过一列开垦。
    drag(&mut rig, &ROW, 1.0);
    assert_cells(&rig, &ROW, 0, "base:farmland", "按住开垦");

    // 按住扫过一列播种。先种这一列，后种的方田挡不住瞄它。
    rig.hold("seed_wheat");
    drag(&mut rig, &ROW, 1.0);
    assert_cells(&rig, &ROW, 1, "base:crop_wheat_s1", "按住播种");
    assert_eq!(rig.count("seed_wheat"), 9);
    // 潜行播种 3×3。
    rig.aim(top(CENTER, 1.0));
    rig.click(true);
    assert_cells(&rig, &field, 1, "base:crop_wheat_s1", "3×3 播种");
    assert_eq!(rig.count("seed_wheat"), 0);

    rig.grow(200);
    rig.settle();
    assert_cells(&rig, &field, 1, "base:crop_wheat_s4", "长熟");
    assert_cells(&rig, &ROW, 1, "base:crop_wheat_s4", "长熟");

    // 潜行收割 3×3：瞄中间那株的穗尖。
    rig.hold("wooden_hoe");
    rig.refused.clear();
    rig.aim(top(CENTER, 1.95));
    rig.click(true);
    assert_cells(&rig, &field, 1, "base:crop_wheat_s1", "3×3 收割");
    let after_square = rig.count("produce_wheat");
    assert!(after_square >= 9, "九株都有收成：{after_square}");
    // 按住扫过一列收割。
    drag(&mut rig, &ROW, 1.95);
    assert_cells(&rig, &ROW, 1, "base:crop_wheat_s1", "按住收割");
    assert!(rig.count("produce_wheat") >= after_square + 3);
}
