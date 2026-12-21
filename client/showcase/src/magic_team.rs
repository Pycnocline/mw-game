//! 魔法分区的团队研究与谐质装备两行：不绑方块，直接对世界级系统下命令。
//!
//! 搭建时登记样本、解锁研究、穿护盾与收纳袋并受击；读档后核对状态确实存下来了。
//! 期望值由规则独立推导：
//! - 样本 `rigid 4 flow 4` 刚好够“谐质基础”研究（需求 rigid 4、flow 4），读档后再登记同一件返回 0；
//! - “仪式基础”要 heat 10、rigid 10、flow 10，样本只有 rigid 4、flow 4，缺口按谐质顺序为
//!   rigid=6,flow=6,heat=10；
//! - 护盾满值 20：搭建时吸收 15 余 5；读档后距受击已超过 30 秒脱战回满，受击 100 穿过 80；
//! - 收纳袋放 100 件、堆叠上限 64，全部放得下，读档后取 100 实取 100。

use mw_play::VoxelGame;

const RESEARCH: &str = "base:research_store";
const GEAR: &str = "base:magic_gear";

fn send(game: &mut VoxelGame, target: &str, text: &str) -> Result<Vec<u8>, String> {
    game.site_system_command(target, 1, text)
        .map_err(|e| format!("{target} 命令 {text}：{e}"))
}

/// 搭建：登记样本、解锁、穿装备并受击。失败写成 `FAIL` 行。
pub fn build(game: &mut VoxelGame) -> Vec<String> {
    let script: [(&str, &str); 7] = [
        (RESEARCH, "register base:iron_ingot rigid 4 flow 4"),
        (RESEARCH, "unlock base:research_essence_basic"),
        (GEAR, "equip shield"),
        (GEAR, "equip pouch"),
        (GEAR, "hit 15"),
        (GEAR, "pouch_put base:stone 100 64"),
        (GEAR, "equip reach"),
    ];
    let mut lines = Vec::new();
    for (target, text) in script {
        if let Err(e) = send(game, target, text) {
            lines.push(format!("FAIL {e}"));
        }
    }
    lines
}

fn line(name: &str, got: Result<Vec<u8>, String>, want: &str) -> String {
    let got = got.map(|o| match o.as_slice() {
        [a, b, c, d] => u32::from_le_bytes([*a, *b, *c, *d]).to_string(),
        [x] => x.to_string(),
        _ => String::new(),
    });
    match got {
        Ok(g) if g == want => format!("读档后：ok {name} {want}"),
        Ok(g) => format!("读档后：FAIL {name} 应为 {want}，实际 {g}"),
        Err(e) => format!("读档后：FAIL {name} {e}"),
    }
}

/// 读档后核对；会改动装备状态，只调用一次。
pub fn verify(game: &mut VoxelGame) -> Vec<String> {
    let ask = send;
    let mut lines = vec![line(
        "样本已存档（重复登记返回 0）",
        ask(game, RESEARCH, "register base:iron_ingot rigid 4 flow 4"),
        "0",
    )];
    lines.push(
        match ask(game, RESEARCH, "unlock base:research_ritual_basic") {
            Err(e) if e.contains("缺口：rigid=6,flow=6,heat=10") => {
                "读档后：ok 仪式基础缺口 rigid=6,flow=6,heat=10".to_owned()
            }
            other => format!("读档后：FAIL 仪式基础缺口，实际 {other:?}"),
        },
    );
    lines.push(line(
        "护盾回满后受击 100 穿过",
        ask(game, GEAR, "hit 100"),
        "80",
    ));
    lines.push(line("远伸护符已存档", ask(game, GEAR, "reach 5"), "7"));
    lines.push(line(
        "收纳袋取 100",
        ask(game, GEAR, "pouch_take base:stone 100"),
        "100",
    ));
    lines
}
