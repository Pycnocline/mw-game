//! 量耗时：很多辆载具各带一屋子机器，同时开着。
#![cfg(feature = "factory")]
#[allow(dead_code)] // 场地工具只用到一部分。
mod cargo_yard;

use cargo_yard::{idle, Yard, FLOOR};
use glam::Vec3;
use mw_world::BlockPos;

/// 量耗时用：30 辆车，每辆 15 台粉碎机、两排电线和 10 台发电机。`--release -- --ignored --nocapture`。
#[test]
#[ignore = "只在量耗时的时候跑"]
fn thirty_workshops_on_wheels() {
    let dir = std::env::temp_dir().join(format!("mw-works-pace-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut y = Yard::open(&dir, None, Vec3::new(0.5, FLOOR as f32 + 9.0, 0.5));
    let corners = [-22, 21].map(|x| [-22, 21].map(|z| BlockPos::new(x, FLOOR, z)));
    while corners
        .iter()
        .flatten()
        .any(|&at| y.game.block(at).is_none())
    {
        y.run(&idle(), 1);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    for x in -22..22 {
        for z in -22..22 {
            y.set(BlockPos::new(x, FLOOR, z), "base:stone");
        }
    }
    let cores: Vec<BlockPos> = (0..30)
        .map(|i| BlockPos::new(-19 + i % 6 * 7, FLOOR + 2, -14 + i / 6 * 7))
        .collect();
    for core in &cores {
        for x in -2i32..=2 {
            for z in -2i32..=2 {
                y.set(core.offset([x, 0, z]), "base:planks");
                let kind = if x.abs() == 1 {
                    y.set(core.offset([x, 2, z]), "base:generator");
                    "base:cable_t1"
                } else {
                    "base:crusher"
                };
                y.set(core.offset([x, 1, z]), kind);
                if (x.abs(), z.abs()) == (2, 2) {
                    y.set(core.offset([x, -1, z]), "base:vehicle_wheel");
                }
            }
        }
        y.set(*core, "base:vehicle_core");
    }
    y.run(&idle(), 5);
    let coal = y.item("coal");
    for core in &cores {
        let shop = y.game.industry().unwrap();
        for (x, z) in (-2i32..=2).flat_map(|x| (-2..=2).map(move |z| (x, z))) {
            if x.abs() == 1 {
                let power = core.offset([x, 2, z]);
                assert!(shop.add_fuel(power, "coal", 60) > 0);
            } else {
                let put = shop.with_machine(core.offset([x, 1, z]), |m| m.input.insert(coal.0, 60));
                assert_eq!(put, Some(60));
            }
        }
    }
    let pace = |y: &mut Yard| {
        y.run(&idle(), 120);
        let from = std::time::Instant::now();
        y.run(&idle(), 300);
        from.elapsed().as_secs_f64() * 1000.0 / 300.0
    };
    let dust = y.item("powder_coal").0;
    let made = |y: &mut Yard, tops: &[BlockPos]| -> u32 {
        let shop = y.game.industry().unwrap();
        let cells = tops.iter().flat_map(|top| {
            (-2..=2).flat_map(move |x| (-2..=2).map(move |z| top.offset([x, 1, z])))
        });
        cells
            .filter_map(|at| shop.read_machine(at, |unit| unit.output.count(dust)))
            .sum()
    };
    println!("停在地上，每帧 {:.2} 毫秒", pace(&mut y));
    let ground = made(&mut y, &cores);
    assert!(ground >= 450, "每台都开着：{ground}");
    let mut worst = 0.0f64;
    let from = std::time::Instant::now();
    let mut keys = Vec::new();
    for core in &cores {
        let from = std::time::Instant::now();
        keys.push(y.game.launch_vehicle(*core).unwrap());
        y.run(&idle(), 1);
        y.game.leave_vehicle();
        worst = worst.max(from.elapsed().as_secs_f64() * 1000.0);
    }
    println!(
        "出发 30 辆共 {:.0} 毫秒，最慢一辆 {worst:.1} 毫秒",
        from.elapsed().as_secs_f64() * 1000.0
    );
    println!("全部在车上，每帧 {:.2} 毫秒", pace(&mut y));
    assert_eq!(y.game.vehicles().len(), 30);
    let tops: Vec<BlockPos> = keys
        .iter()
        .map(|&key| mw_fleet::pocket(key, BlockPos::new(0, 0, 0)))
        .collect();
    let aboard = made(&mut y, &tops);
    println!("粉碎出来：地上 {ground} 份，上车后共 {aboard} 份");
    assert!(aboard >= ground + 450, "上车后每台都接着开");
    drop(y);
    let _ = std::fs::remove_dir_all(dir);
}
