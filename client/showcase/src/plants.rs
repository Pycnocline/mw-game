//! 大型发电设备分区：大型焚烧炉与大型汽轮机两座多方块，像玩家一样搭出结构、灌料，
//! 随游戏时间把废料或蒸汽变成发电缓冲里的电，存档重读后继续发电才算通过。
//!
//! 两座设备各自孤立，不连电网：验证读的是各自能量口在电网里登记的发电缓冲。
//! 布局与 `mw-factory-host` 的集成测试一致（那里手算了出电量），这里只看“真的在发电”。

use crate::ctx::{advance_ms, goto, put, revive, settle};
use crate::ZoneReport;
use mw_play::VoxelGame;
use mw_world::{BlockPos, BlockRegistry};

/// 焚烧炉控制器位置。
pub const BURNER: BlockPos = BlockPos {
    x: 340,
    y: 66,
    z: 0,
};

/// 汽轮机控制器位置。
pub const TURBINE: BlockPos = BlockPos {
    x: 340,
    y: 66,
    z: 20,
};

/// 焚烧炉的口：入料、出灰、两个能量口（相对控制器）。
const BURNER_PORTS: [([i32; 3], &str); 4] = [
    ([-1, 0, 1], "port_item_in"),
    ([0, -1, 1], "port_item_out"),
    ([1, 0, 1], "port_energy_t3"),
    ([0, 0, 2], "port_energy_t3"),
];

/// 汽轮机的口：进汽、冷凝水出口、两个能量口。
const TURBINE_PORTS: [([i32; 3], &str); 4] = [
    ([0, 0, 5], "turbine_steam_inlet_t3"),
    ([0, -1, 3], "turbine_condensate_outlet_t3"),
    ([-1, 0, 3], "port_energy_t3"),
    ([1, 0, 3], "port_energy_t3"),
];

pub(crate) fn off(o: BlockPos, d: [i32; 3]) -> BlockPos {
    BlockPos::new(o.x + d[0], o.y + d[1], o.z + d[2])
}

pub(crate) fn block(game: &VoxelGame, name: &str) -> Result<mw_world::BlockId, String> {
    game.registry()
        .lookup(&format!("base:{name}"))
        .ok_or(format!("缺少方块 {name}"))
}

/// 搭一座：外壳三乘三乘 `len`，控制器在 `z=0`，空出 `holes`，再放口。
fn assemble(
    game: &mut VoxelGame,
    o: BlockPos,
    (shell, len): (&str, i32),
    controller: &str,
    holes: &[[i32; 3]],
    ports: &[([i32; 3], &str)],
) -> Result<(), String> {
    let shell = block(game, shell)?;
    for x in -1..=1 {
        for y in -1..=1 {
            for z in 0..len {
                if !holes.contains(&[x, y, z]) {
                    put(game, off(o, [x, y, z]), shell)?;
                }
            }
        }
    }
    let id = block(game, controller)?;
    put(game, o, id)?;
    for (d, name) in ports {
        let id = block(game, name)?;
        put(game, off(o, *d), id)?;
    }
    settle(game, 5);
    Ok(())
}

/// 发电缓冲合计（毫单位）：读设备两个能量口在电网里登记的发电源。
pub(crate) fn buffered(game: &mut VoxelGame, o: BlockPos, ports: &[([i32; 3], &str)]) -> u64 {
    let Some(ind) = game.industry() else {
        return 0;
    };
    ports
        .iter()
        .filter(|(_, n)| n.starts_with("port_energy"))
        .filter_map(|(d, _)| ind.shop.factory.power.site_source(off(o, *d)))
        .map(|i| ind.shop.factory.plant.grid().fuel(i))
        .sum()
}

/// 放空发电缓冲：缓冲满了不再增加，放空后才看得出还在不在发。
pub(crate) fn drain(game: &mut VoxelGame, o: BlockPos, ports: &[([i32; 3], &str)]) {
    let Some(ind) = game.industry() else {
        return;
    };
    let factory = &mut ind.shop.factory;
    for (d, _) in ports.iter().filter(|(_, n)| n.starts_with("port_energy")) {
        if let Some(i) = factory.power.site_source(off(o, *d)) {
            factory.plant.grid_mut().take_fuel(i);
        }
    }
}

/// 往入料口放塑料边角。
fn feed_waste(game: &mut VoxelGame) -> Result<(), String> {
    let ind = game.industry().ok_or("工业未装配")?;
    let id = ind
        .items()
        .id("plastic_scrap")
        .ok_or("缺少物品 plastic_scrap")?
        .0;
    let at = off(BURNER, BURNER_PORTS[0].0);
    match ind.with_machine(at, |mach| mach.input.insert(id, 10)) {
        Some(n) if n > 0 => Ok(()),
        got => Err(format!(
            "焚烧炉入料口放不进塑料边角：插入结果 {got:?}，入料口是机器={}，方块={:?}",
            ind.is_machine(at),
            game.block(at)
        )),
    }
}

/// 往进汽口灌蒸汽，往控制器放一件铁叶轮。
fn feed_steam(game: &mut VoxelGame) -> Result<(), String> {
    let ind = game.industry().ok_or("工业未装配")?;
    let steam = ind.shop.fluid_id("steam").ok_or("缺少流体 steam")?;
    let rotor = ind
        .items()
        .id("turbine_rotor_iron")
        .ok_or("缺少物品 turbine_rotor_iron")?
        .0;
    let inlet = off(TURBINE, TURBINE_PORTS[0].0);
    ind.with_machine(inlet, |mach| {
        mach.tanks_in[0]
            .write()
            .ok()
            .and_then(|mut t| t.fill(steam, 1_500).ok())
    })
    .flatten()
    .ok_or("汽轮机进汽口灌不进蒸汽")?;
    ind.with_machine(TURBINE, |mach| mach.input.insert(rotor, 1))
        .filter(|n| *n > 0)
        .ok_or("汽轮机控制器放不进叶轮")?;
    Ok(())
}

/// 搭两座设备，灌料后推进游戏时间。
pub fn build(game: &mut VoxelGame) -> Result<ZoneReport, String> {
    let mut report = ZoneReport {
        id: "plants".into(),
        center: [BURNER.x, BURNER.y, BURNER.z],
        title: "大型焚烧炉与汽轮机，灌料后向发电缓冲出电".into(),
        lines: Vec::new(),
    };
    revive(game);
    goto(game, BURNER)?;
    assemble(
        game,
        BURNER,
        ("incinerator_large_liner_t3", 3),
        "incinerator_large_controller_t3",
        &[[0, 0, 0], [0, 0, 1]],
        &BURNER_PORTS,
    )?;
    // 炉顶后侧的烟囱。
    let liner = block(game, "incinerator_large_liner_t3")?;
    for y in 2..=4 {
        put(game, off(BURNER, [0, y, 2]), liner)?;
    }
    // 结构成形与口开容量发生在第一次推进里，灌料前先走一小段。
    advance_ms(game, 200);
    if let Err(e) = feed_waste(game) {
        report.lines.push(format!("FAIL {e}"));
    }
    goto(game, TURBINE)?;
    assemble(
        game,
        TURBINE,
        ("shell_t1", 6),
        "turbine_controller_t3",
        &[[0, 0, 0], [0, 0, 5]],
        &TURBINE_PORTS,
    )?;
    advance_ms(game, 200);
    if let Err(e) = feed_steam(game) {
        report.lines.push(format!("FAIL {e}"));
    }
    advance_ms(game, 10_000);
    report
        .lines
        .push(check(game, "焚烧炉", BURNER, &BURNER_PORTS, 0));
    report
        .lines
        .push(check(game, "汽轮机", TURBINE, &TURBINE_PORTS, 0));
    let parts = [("焚烧炉控制器", BURNER), ("汽轮机控制器", TURBINE)];
    report.lines.extend(crate::looks::check(game, &parts));
    Ok(report)
}

fn check(
    game: &mut VoxelGame,
    name: &str,
    o: BlockPos,
    ports: &[([i32; 3], &str)],
    before: u64,
) -> String {
    let now = buffered(game, o, ports);
    if now > before {
        format!("ok {name}发电缓冲 {before} → {now} 毫单位")
    } else {
        format!("FAIL {name}没有发电（缓冲 {before} → {now}）")
    }
}

/// 读档后再灌料推进，发电缓冲要继续增加。
pub fn verify(game: &mut VoxelGame) -> Result<Vec<String>, String> {
    goto(game, BURNER)?;
    goto(game, TURBINE)?;
    settle(game, 30);
    let before = [
        buffered(game, BURNER, &BURNER_PORTS),
        buffered(game, TURBINE, &TURBINE_PORTS),
    ];
    // 读档后的结构与口容量也在第一次推进里恢复。
    advance_ms(game, 200);
    let mut lines = Vec::new();
    for fed in [feed_waste(game), feed_steam(game)] {
        if let Err(e) = fed {
            lines.push(format!("FAIL 读档后{e}"));
        }
    }
    advance_ms(game, 10_000);
    lines.extend([
        check(game, "读档后焚烧炉", BURNER, &BURNER_PORTS, before[0]),
        check(game, "读档后汽轮机", TURBINE, &TURBINE_PORTS, before[1]),
    ]);
    Ok(lines)
}
