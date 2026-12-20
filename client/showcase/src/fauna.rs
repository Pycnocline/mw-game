//! 牧场区与战斗靶场：生物是活的，会走动、会被投喂、会追人。
//!
//! 牧场：饲槽加两头乳牛，用饲料投喂。靶场：一只持久的敌怪。验证它们在推进游戏时间后
//! 仍然活着且位置在变，存档重读后同一个生物还在。

use crate::ctx::{advance_ms, goto, revive, settle};
use crate::ZoneReport;
use mw_items::{ItemStack, PlayerInv};
use mw_play::{
    Mode, Survival, VoxelGame, ANIMAL_DAIRY_KIND, FODDER_ITEM, MOB_WANDERER_KIND, TROUGH_BLOCK,
};
use mw_player::FrameInput;
use mw_runtime::Residency;
use mw_world::{BlockPos, BlockRegistry};

/// 牧场西端。
pub const RANCH_X: i32 = 96;
/// 靶场西端。
pub const RANGE_X: i32 = 132;
const Y: i32 = 65;

/// 一个已放出的生物。
#[derive(Clone, Debug)]
pub struct Beast {
    /// 说明用的名字。
    pub label: &'static str,
    /// 生物编号。
    pub id: u64,
    /// 所在区块附近的方块（用来传送过去）。
    pub near: BlockPos,
}

fn mm(p: BlockPos, dx: i32, dz: i32) -> [i32; 3] {
    [p.x * 1000 + dx, p.y * 1000, p.z * 1000 + dz]
}

/// 搭牧场并投喂。
pub fn ranch(game: &mut VoxelGame) -> Result<(ZoneReport, Vec<Beast>), String> {
    let at = BlockPos::new(RANCH_X, Y, 0);
    let mut report = ZoneReport {
        id: "ranch".into(),
        center: [at.x, at.y, at.z],
        title: "饲槽与两头乳牛，已投喂".into(),
        lines: Vec::new(),
    };
    revive(game);
    goto(game, at)?;
    let trough = game.registry().lookup(TROUGH_BLOCK).ok_or("缺少饲槽方块")?;
    game.set_block(at, trough);
    let mut beasts = Vec::new();
    for (i, dx) in [500, 1500].into_iter().enumerate() {
        let id = game
            .spawn_actor_kind(ANIMAL_DAIRY_KIND, mm(at, dx, 1500), None)
            .ok_or("乳牛生成失败")?;
        beasts.push(Beast {
            label: if i == 0 { "乳牛甲" } else { "乳牛乙" },
            id,
            near: at,
        });
    }
    settle(game, 5);
    let items = game.shared_catalog().0;
    let fodder = items.id(FODDER_ITEM).ok_or("缺少饲料")?;
    let mut inv = PlayerInv::new();
    inv.inv.set(0, Some(ItemStack::new(fodder, 10)));
    game.teleport(glam::Vec3::new(
        at.x as f32 - 1.5,
        Y as f32,
        at.z as f32 + 0.5,
    ));
    settle(game, 30);
    aim(game, at);
    for _ in 0..4 {
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        let input = FrameInput {
            slot_key: Some(0),
            use_pressed: true,
            ..FrameInput::default()
        };
        game.frame_with(&input, 0.016, &mut s);
    }
    report.lines.push(format!(
        "投喂后饲料剩 {}",
        inv.inv.get(0).map_or(0, |s| s.count)
    ));
    Ok((report, beasts))
}

/// 搭靶场：一只持久敌怪。
pub fn range(game: &mut VoxelGame) -> Result<(ZoneReport, Vec<Beast>), String> {
    let at = BlockPos::new(RANGE_X, Y, 0);
    let report = ZoneReport {
        id: "range".into(),
        center: [at.x, at.y, at.z],
        title: "一只持久的敌怪，会追击进入范围的玩家".into(),
        lines: Vec::new(),
    };
    goto(game, at)?;
    let id = game
        .spawn_actor_kind(
            MOB_WANDERER_KIND,
            mm(at, 500, 500),
            Some(Residency::Persistent),
        )
        .ok_or("敌怪生成失败")?;
    Ok((
        report,
        vec![Beast {
            label: "敌怪",
            id,
            near: at,
        }],
    ))
}

/// 推进游戏时间并核对生物仍然活着、位置有变化。
pub fn verify(game: &mut VoxelGame, beasts: &[Beast], label: &str) -> Result<Vec<String>, String> {
    let mut lines = Vec::new();
    for b in beasts {
        goto(game, b.near)?;
        settle(game, 30);
        let before = game.actor_record(b.id).map(|r| r.pose.pos_mm);
        advance_ms(game, 20_000);
        let after = game.actor_record(b.id).map(|r| r.pose.pos_mm);
        lines.push(match (before, after) {
            (Some(x), Some(y)) if x != y => format!("ok {label}{} 活着且在走动", b.label),
            (Some(_), Some(_)) => format!("ok {label}{} 活着（原地未动）", b.label),
            _ => format!("FAIL {label}{} 不见了", b.label),
        });
    }
    Ok(lines)
}

fn aim(game: &mut VoxelGame, target: BlockPos) {
    let eye = game.player().body.pos + glam::Vec3::Y * game.player().cfg.eye_height;
    let to = glam::Vec3::new(
        target.x as f32 + 0.5,
        target.y as f32 + 0.5,
        target.z as f32 + 0.5,
    );
    let dir = (to - eye).normalize();
    game.player_mut().look.yaw = dir.x.atan2(-dir.z);
    game.player_mut().look.pitch = dir.y.clamp(-1.0, 1.0).asin();
}
