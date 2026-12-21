//! 可以直接试下单的小产线：装配台做木棒，供料口接通电的粉碎机磨铜粉。
//!
//! 从上往下看（x 向东，z 向南），第一行是盘架、线路和库存终端：
//!
//! ```text
//! 盘架    线缆  库存终端
//! 装配台  线缆  编码终端
//! 供料终端 线缆  供料口  粉碎机  电缆  发电机
//! ```

use super::{term, AT};
use crate::ctx::{put, settle};
use mw_play::{disk_for, PatternDraft, VoxelGame};
use mw_world::{BlockPos, BlockRegistry};

/// 盘里备的原料。
const STOCK: [(&str, u32); 3] = [
    ("plank", 256),
    ("copper_ore", 256),
    ("vault_rcard_blank", 16),
];
const MADE: [&str; 2] = ["stick", "copper_dust"];
const COAL: u32 = 64;

fn at(dx: i32, dz: i32) -> BlockPos {
    BlockPos::new(AT.x + dx, AT.y, AT.z + dz)
}

fn item(game: &VoxelGame, key: &str) -> Result<u32, String> {
    game.items()
        .id(key)
        .map(|i| i.0)
        .ok_or(format!("缺少物品 {key}"))
}

/// 在编码终端写一张卡，放进装配台或供料口。
fn card(game: &mut VoxelGame, draft: &PatternDraft, into: BlockPos) -> Result<(), String> {
    let (card, _) = game
        .pattern_write(term(), draft, true)
        .map_err(|e| format!("写卡失败：{e:?}"))?;
    game.pattern_insert(into, 0, card)
        .then_some(())
        .ok_or("工艺卡放不进去".to_string())
}

pub fn build(game: &mut VoxelGame) -> Result<(), String> {
    for (pos, name) in [
        (at(1, 1), "base:vault_line_light"),
        (at(1, 2), "base:vault_line_light"),
        (at(0, 1), "base:vault_assembler"),
        (at(2, 1), "base:vault_term_card"),
        (at(0, 2), "base:vault_term_feed"),
        (at(2, 2), "base:vault_port_feed"),
        (at(3, 2), "base:crusher"),
        (at(4, 2), "base:cable"),
        (at(5, 2), "base:generator"),
    ] {
        let id = game
            .registry()
            .lookup(name)
            .ok_or(format!("缺少方块 {name}"))?;
        put(game, pos, id)?;
    }
    settle(game, 5);
    let disk = disk_for("vault_disk_3").ok_or("缺少库网盘")?;
    game.vault()
        .ok_or("库网未装配")?
        .racks()
        .insert(AT, 0, disk)
        .map_err(|e| format!("放盘失败：{e:?}"))?;
    for (key, n) in STOCK {
        let id = item(game, key)?;
        if game.vault_put_item(term(), id, n) != n {
            return Err(format!("原料存不进：{key}"));
        }
    }
    let plank = item(game, "plank")?;
    let mut sticks = PatternDraft::default();
    sticks.inputs[1] = Some((plank, 1));
    sticks.inputs[4] = Some((plank, 1));
    card(game, &sticks, at(0, 1))?;
    let mut dust = PatternDraft {
        processing: true,
        ..PatternDraft::default()
    };
    dust.inputs[0] = Some((item(game, "copper_ore")?, 2));
    dust.outputs[0] = Some((item(game, "copper_dust")?, 3));
    card(game, &dust, at(2, 2))?;
    let fed = game
        .industry()
        .ok_or("工业未装配")?
        .add_fuel(at(5, 2), "coal", COAL);
    (fed > 0).then_some(()).ok_or("发电机加不进煤".to_string())
}

/// 两样成品都能下单，计划不缺料为通过。不真的下单，留给玩家。
pub fn check(game: &mut VoxelGame, label: &str) -> String {
    for key in MADE {
        let ready = item(game, key)
            .ok()
            .and_then(|id| game.order_plan(term(), id, 12))
            .is_some_and(|p| p.ready);
        if !ready {
            return format!("FAIL {label}{key} 下不了单");
        }
    }
    format!("ok {label}木棒和铜粉可以下单")
}
