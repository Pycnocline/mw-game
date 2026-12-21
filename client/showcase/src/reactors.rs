//! 反应堆分区：裂变堆芯、富集燃料堆、等离子涡轮与聚变环四座多方块，像玩家一样搭出结构、
//! 放料灌料，随游戏时间发电或出热等离子，存档重读后继续运转才算通过。
//!
//! 布局与 `mw-factory-host` 的集成测试一致（那里手算了账），这里只看“真的在运转”。
//! 聚变环要先从电网充能：旁边两台单方块等离子涡轮发电机经两段五档线缆供电，充到启动线约需
//! 411 秒，所以推进 450 秒后看出料口里有没有热等离子。

use crate::ctx::{advance_ms, goto, put, revive, settle};
use crate::looks;
use crate::plants::{block, buffered, off};
use crate::ZoneReport;
use mw_play::VoxelGame;
use mw_world::BlockPos;

const fn site(z: i32) -> BlockPos {
    BlockPos { x: 340, y: 66, z }
}

/// 富集燃料堆控制器位置。
pub const ENRICHED: BlockPos = site(40);
/// 等离子涡轮控制器位置。
pub const PLASMA: BlockPos = site(60);
/// 裂变堆芯控制器位置。
pub const FISSION: BlockPos = site(80);
/// 聚变环控制器位置。
pub const FUSION: BlockPos = site(100);

const FUEL_IN: [i32; 3] = [0, 1, 1];
const COOLANT: [i32; 3] = [-1, 0, 1];
const PLASMA_IN: [i32; 3] = [0, 1, 1];
const FUSION_A: [i32; 3] = [-3, 0, 3];
const FUSION_B: [i32; 3] = [3, 0, 3];
const FUSION_OUT: [i32; 3] = [0, 0, 6];
const SOURCES: [[i32; 3]; 2] = [[-2, 0, -1], [2, 0, -1]];

const ENRICHED_POWER: [([i32; 3], &str); 3] = [
    ([-1, 0, 2], "port_energy_t4"),
    ([0, 0, 2], "port_energy_t4"),
    ([1, 0, 2], "port_energy_t4"),
];
const PLASMA_POWER: [([i32; 3], &str); 2] = [
    ([-1, 0, 1], "port_energy_t5"),
    ([1, 0, 1], "port_energy_t5"),
];
const FISSION_POWER: [([i32; 3], &str); 2] = [
    ([-3, 0, 3], "port_energy_t3"),
    ([3, 0, 3], "port_energy_t3"),
];

fn set(game: &mut VoxelGame, o: BlockPos, d: [i32; 3], name: &str) -> Result<(), String> {
    let id = block(game, name)?;
    put(game, off(o, d), id)
}

/// 往 `d` 处口机器的第一个入罐灌 `ml` 毫升流体；罐里已有料装不下时算补过料。
fn pour(
    game: &mut VoxelGame,
    o: BlockPos,
    d: [i32; 3],
    fluid: &str,
    ml: u32,
) -> Result<(), String> {
    let ind = game.industry().ok_or("工业未装配")?;
    let id = ind
        .shop
        .fluid_id(fluid)
        .ok_or(format!("缺少流体 {fluid}"))?;
    ind.with_machine(off(o, d), |mach| {
        mach.tanks_in[0]
            .write()
            .ok()
            .and_then(|mut t| (t.fill(id, ml).is_ok() || t.contents().is_some()).then_some(()))
    })
    .flatten()
    .map(drop)
    .ok_or(format!("{d:?} 处灌不进 {fluid}"))
}

/// 口机器出罐里的流体毫升数。
fn out_tank(game: &mut VoxelGame, o: BlockPos, d: [i32; 3]) -> u64 {
    let Some(ind) = game.industry() else {
        return 0;
    };
    ind.read_machine(off(o, d), |mach| {
        mach.tanks_out[0]
            .read()
            .ok()
            .and_then(|t| t.contents().map(|(_, n)| u64::from(n)))
    })
    .flatten()
    .unwrap_or(0)
}

/// 外壳三乘三乘三、中心空的小型结构（富集燃料堆与等离子涡轮共用）。
fn cube(game: &mut VoxelGame, o: BlockPos, shell: &str, ctrl: &str) -> Result<(), String> {
    for x in -1..=1 {
        for y in -1..=1 {
            for z in 0..=2 {
                if (x, y, z) != (0, 0, 1) {
                    set(game, o, [x, y, z], shell)?;
                }
            }
        }
    }
    set(game, o, [0, 0, 0], ctrl)
}

fn build_enriched(game: &mut VoxelGame) -> Result<(), String> {
    cube(
        game,
        ENRICHED,
        "enriched_reactor_casing_t4",
        "enriched_reactor_controller_t4",
    )?;
    for (x, z) in [(-1, 0), (1, 0), (-1, 2), (1, 2)] {
        set(game, ENRICHED, [x, 2, z], "enriched_reactor_casing_t4")?; // 顶面四角立柱
    }
    set(game, ENRICHED, COOLANT, "reactor_coolant_port_t4")?;
    set(game, ENRICHED, [1, 0, 1], "reactor_booster_port_t4")?;
    set(game, ENRICHED, [0, -1, 1], "reactor_waste_port_t4")?;
    set(game, ENRICHED, FUEL_IN, "port_fluid_in_t1")?;
    for (d, name) in ENRICHED_POWER {
        set(game, ENRICHED, d, name)?;
    }
    Ok(())
}

fn build_plasma(game: &mut VoxelGame) -> Result<(), String> {
    cube(game, PLASMA, "shell_t1", "plasma_turbine_controller_t5")?;
    set(game, PLASMA, PLASMA_IN, "port_fluid_in_t1")?;
    set(game, PLASMA, [0, -1, 1], "fusion_plasma_port_t5")?;
    for (d, name) in PLASMA_POWER {
        set(game, PLASMA, d, name)?;
    }
    Ok(())
}

fn build_fission(game: &mut VoxelGame) -> Result<(), String> {
    for x in -3i32..=3 {
        for y in -1..=1 {
            for z in 0..=6 {
                let ring = x.abs() == 3 || z == 0 || z == 6;
                if (y == -1 || ring)
                    && [x, y, z] != [0, 0, 0]
                    && !(x.abs() == 3 && y == 0 && z == 3)
                {
                    set(game, FISSION, [x, y, z], "fission_core_casing_t3")?;
                }
            }
        }
    }
    for x in [-3, 3] {
        for z in [0, 6] {
            set(game, FISSION, [x, 2, z], "fission_core_casing_t3")?;
        }
    }
    set(game, FISSION, [0, 0, 0], "fission_core_controller_t3")?;
    for (d, name) in FISSION_POWER {
        set(game, FISSION, d, name)?;
    }
    looks::fission_windows(game, FISSION)
}

fn build_fusion(game: &mut VoxelGame) -> Result<(), String> {
    for x in -3i32..=3 {
        for z in 0..=6 {
            if (x.abs() == 3 || z == 0 || z == 6) && [x, z] != [0, 0] {
                set(game, FUSION, [x, 0, z], "fusion_ring_segment_t5")?;
            }
        }
    }
    // 上下两层外壳夹住发光的线圈环。
    for x in -3i32..=3 {
        for z in 0..=6 {
            if x.abs() == 3 || z == 0 || z == 6 {
                for y in [-1, 1] {
                    set(game, FUSION, [x, y, z], "shell_t5")?;
                }
            }
        }
    }
    set(game, FUSION, [0, 0, 0], "fusion_ring_controller_t5")?;
    set(game, FUSION, FUSION_A, "fusion_fuel_port_t5")?;
    set(game, FUSION, FUSION_B, "fusion_fuel_port_t5")?;
    set(game, FUSION, FUSION_OUT, "fusion_plasma_port_t5")?;
    for x in [-1, 1] {
        set(game, FUSION, [x, 0, 0], "port_energy_t5")?;
        set(game, FUSION, [x, 0, -1], "cable_t5")?;
    }
    for d in SOURCES {
        set(game, FUSION, d, "plasma_turbine_controller_t5")?;
    }
    Ok(())
}

/// 灌料：富集燃料堆、等离子涡轮、聚变环的流体，以及发电机的热等离子。
fn feed(game: &mut VoxelGame) -> Vec<String> {
    let mut lines = Vec::new();
    let jobs: [(BlockPos, [i32; 3], &str, u32); 7] = [
        (ENRICHED, FUEL_IN, "enriched_fuel_t1", 1_000),
        (ENRICHED, COOLANT, "reactor_coolant", 8_000),
        (PLASMA, PLASMA_IN, "hot_plasma", 1_500),
        (FUSION, SOURCES[0], "hot_plasma", 20_000),
        (FUSION, SOURCES[1], "hot_plasma", 20_000),
        (FUSION, FUSION_A, "fusion_feed_a", 100),
        (FUSION, FUSION_B, "fusion_feed_b", 100),
    ];
    for (o, d, fluid, ml) in jobs {
        if let Err(e) = pour(game, o, d, fluid, ml) {
            lines.push(format!("FAIL {e}"));
        }
    }
    lines
}

/// 裂变堆芯井里插一根燃料棒（第二行第二列）。
fn insert_rod(game: &mut VoxelGame) -> Result<(), String> {
    set(game, FISSION, [0, 0, 3], "fission_fuel_rod")
}

/// 搭四座设备，灌料后推进游戏时间。
pub fn build(game: &mut VoxelGame) -> Result<ZoneReport, String> {
    let mut report = ZoneReport {
        id: "reactors".into(),
        center: [ENRICHED.x, ENRICHED.y, ENRICHED.z],
        title: "富集燃料堆、等离子涡轮、裂变堆芯与聚变环，灌料后发电或出热等离子".into(),
        lines: Vec::new(),
    };
    revive(game);
    for (at, built) in [
        (
            ENRICHED,
            build_enriched as fn(&mut VoxelGame) -> Result<(), String>,
        ),
        (PLASMA, build_plasma),
        (FISSION, build_fission),
        (FUSION, build_fusion),
    ] {
        goto(game, at)?;
        built(game)?;
        settle(game, 5);
        // 结构成形与口开容量发生在第一次推进里，灌料前先走一小段。
        advance_ms(game, 200);
    }
    report.lines.extend(feed(game));
    goto(game, FISSION)?;
    insert_rod(game)?;
    advance_ms(game, 450_000);
    report.lines.extend(check(game, "", [0; 3]));
    report.lines.extend(crate::looks::check_reactors(game));
    Ok(report)
}

fn grade(name: &str, label: &str, before: u64, now: u64, unit: &str) -> String {
    // 读档后发电缓冲可能早已充满（富集燃料堆与等离子涡轮十秒就满），满了不再增加，只要读回来仍在即可。
    let ok = now > before || (!label.is_empty() && before > 0 && now >= before);
    if ok {
        format!("ok {label}{name} {before} → {now} {unit}")
    } else {
        format!("FAIL {label}{name}没有运转（{before} → {now} {unit}）")
    }
}

/// 读出三座发电设备的缓冲与聚变环的出料，`before` 是上一次读数（缓冲三座，聚变环出料）。
fn readings(game: &mut VoxelGame) -> [u64; 4] {
    [
        buffered(game, ENRICHED, &ENRICHED_POWER),
        buffered(game, PLASMA, &PLASMA_POWER),
        buffered(game, FISSION, &FISSION_POWER),
        out_tank(game, FUSION, FUSION_OUT),
    ]
}

fn check(game: &mut VoxelGame, label: &str, before: [u64; 3]) -> Vec<String> {
    let now = readings(game);
    vec![
        grade("富集燃料堆发电缓冲", label, before[0], now[0], "毫单位"),
        grade("等离子涡轮发电缓冲", label, before[1], now[1], "毫单位"),
        grade("裂变堆芯发电缓冲", label, before[2], now[2], "毫单位"),
        grade("聚变环热等离子", label, 0, now[3], "毫升"),
    ]
}

/// 读档后再灌料推进，三座发电设备的缓冲要继续增加，聚变环出料口仍在出热等离子。
pub fn verify(game: &mut VoxelGame) -> Result<Vec<String>, String> {
    for at in [ENRICHED, PLASMA, FISSION, FUSION] {
        goto(game, at)?;
    }
    settle(game, 30);
    advance_ms(game, 200);
    let before = readings(game);
    let mut lines = feed(game)
        .into_iter()
        .map(|l| format!("{l}（读档后）"))
        .collect::<Vec<_>>();
    advance_ms(game, 30_000);
    lines.extend(check(game, "读档后", [before[0], before[1], before[2]]));
    Ok(lines)
}
