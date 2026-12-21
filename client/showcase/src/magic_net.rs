//! 魔法分区的谐质存储网络：终端、转换口贴谐罐、泵与管网、自动谐工作台配供给口和箱子。
//!
//! 设备经方块放置绑到站点宿主，设置走站点命令。读档后的核对会取走罐里和网络里的谐质，只调用一次。
//! 期望值由规则独立推导：
//! - 泵与每段管每秒至多 20 谐：源罐 200 经三段管灌进加固罐，30 秒内全部到位，源罐空；
//! - 网络里先存刚 100，转换口再从谐罐吸入 50，工作台做一单用掉 10，终端取刚得 140；
//! - 配方是 2 块石头出 1 块煤，箱里先放 8 块石头，做一单后剩 6 块石头、1 块煤。

use crate::ctx::{goto, put, settle, wait_loaded};
use crate::factory::PLACE_Y;
use mw_play::VoxelGame;
use mw_world::{BlockPos, BlockRegistry};

/// 网络排在五座单机设备南边。
const ORIGIN: (i32, i32) = (252, 4024);

const TERMINAL: (i32, i32) = (0, 0);
const CONVERTER: (i32, i32) = (0, 3);
const INTAKE: (i32, i32) = (1, 3);
const SOURCE: (i32, i32) = (0, 6);
const PUMP: (i32, i32) = (1, 6);
const TARGET: (i32, i32) = (5, 6);
const BENCH: (i32, i32) = (0, -3);
const CHEST: (i32, i32) = (1, -3);
const SUPPLY: (i32, i32) = (0, -4);

const BLOCKS: [((i32, i32), &str); 12] = [
    (TERMINAL, "essence_terminal"),
    (CONVERTER, "essence_converter"),
    (INTAKE, "essence_tank"),
    (SOURCE, "essence_tank_dense"),
    (PUMP, "essence_pump"),
    ((2, 6), "essence_pipe"),
    ((3, 6), "essence_pipe"),
    ((4, 6), "essence_pipe"),
    (TARGET, "essence_tank_reinforced"),
    (BENCH, "essence_auto_workbench"),
    (CHEST, "chest"),
    (SUPPLY, "essence_supply_port"),
];

const STORE: &str = "base:essence_store";

fn at((x, z): (i32, i32)) -> BlockPos {
    BlockPos::new(ORIGIN.0 + x, PLACE_Y, ORIGIN.1 + z)
}

/// 坐标参数文本。
fn xyz(p: (i32, i32)) -> String {
    let p = at(p);
    format!("{} {} {}", p.x, p.y, p.z)
}

fn cmd(game: &mut VoxelGame, p: (i32, i32), op: &str, args: &str) -> Result<Vec<u8>, String> {
    game.site_command(STORE, op, at(p), args)
        .map_err(|e| format!("谐质网络命令 {op} {args}：{e}"))
}

fn item(game: &mut VoxelGame, key: &str) -> Result<mw_items::ItemId, String> {
    game.industry()
        .and_then(|i| i.items().id(key))
        .ok_or_else(|| format!("缺少物品 {key}"))
}

fn chest_count(game: &mut VoxelGame, key: &str) -> Result<u32, String> {
    let id = item(game, key)?;
    let chest = game.chest_at(at(CHEST)).ok_or("工作台旁没有箱子")?;
    let n = chest.read().map_err(|_| "箱子被占用")?.count_of(id.0);
    Ok(n)
}

fn setup(game: &mut VoxelGame) -> Result<(), String> {
    goto(game, at(TERMINAL))?;
    for (p, name) in BLOCKS {
        wait_loaded(game, at(p))?;
        let id = game
            .registry()
            .lookup(&format!("base:{name}"))
            .ok_or(format!("缺少方块 {name}"))?;
        put(game, at(p), id)?;
    }
    settle(game, 5);
    let stone = item(game, "stone")?;
    game.chest_at(at(CHEST))
        .ok_or("工作台旁没有箱子")?
        .write()
        .map_err(|_| "箱子被占用")?
        .give(mw_items::ItemStack::new(stone, 8));
    let link = xyz(TERMINAL);
    let script = [
        (TERMINAL, "insert", "rigid 100".to_owned()),
        (INTAKE, "fill", "rigid 50".to_owned()),
        (CONVERTER, "link", link.clone()),
        (CONVERTER, "set", format!("tank {}", xyz(INTAKE))),
        (SOURCE, "fill", "rigid 200".to_owned()),
        (BENCH, "link", link.clone()),
        (BENCH, "set", format!("chest {}", xyz(CHEST))),
        (BENCH, "set", "need rigid 10".to_owned()),
        (BENCH, "set", "recipe coal 1 stone 2".to_owned()),
        (SUPPLY, "link", link),
        (SUPPLY, "set", format!("bench {}", xyz(BENCH))),
        (BENCH, "set", "batch 1".to_owned()),
    ];
    for (p, op, args) in script {
        cmd(game, p, op, &args)?;
    }
    Ok(())
}

/// 摆好网络并下命令；推进时间由魔法分区统一做。失败写成 `FAIL` 行。
pub fn build(game: &mut VoxelGame) -> Vec<String> {
    match setup(game) {
        Ok(()) => Vec::new(),
        Err(e) => vec![format!("FAIL 谐质网络 {e}")],
    }
}

fn amount(r: Result<Vec<u8>, String>) -> Result<u32, String> {
    let bytes = r?;
    let bytes = bytes.try_into().map_err(|_| "命令返回值不是数量")?;
    Ok(u32::from_le_bytes(bytes))
}

/// 读档后核对；会取走谐质。
pub fn verify(game: &mut VoxelGame) -> Vec<String> {
    let mut lines = Vec::new();
    let mut check = |name: &str, got: Result<u32, String>, want: u32| {
        lines.push(match got {
            Ok(n) if n == want => format!("读档后：ok {name} {want}"),
            Ok(n) => format!("读档后：FAIL {name} 应为 {want}，实际 {n}"),
            Err(e) => format!("读档后：FAIL {name} {e}"),
        });
    };
    if let Err(e) = goto(game, at(TERMINAL)) {
        return vec![format!("读档后：FAIL 谐质网络 {e}")];
    }
    settle(game, 5);
    check(
        "泵经管网灌进加固罐的刚",
        amount(cmd(game, TARGET, "drain", "rigid 500")),
        200,
    );
    check(
        "源罐剩余的刚",
        amount(cmd(game, SOURCE, "drain", "rigid 500")),
        0,
    );
    check(
        "终端取刚",
        amount(cmd(game, TERMINAL, "withdraw", "rigid 600")),
        140,
    );
    check("工作台产出的煤", chest_count(game, "coal"), 1);
    check("箱里剩下的石头", chest_count(game, "stone"), 6);
    lines
}
