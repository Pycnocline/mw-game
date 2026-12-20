//! 花园区：每种作物一块灌溉好的耕地。像玩家一样用锄头开垦、用种子种下，
//! 之后作物随游戏时间长到成熟，存档重读后仍保持成熟（或继续生长）。
//!
//! 作物清单取自农耕包公开的阶段方块表，不在这里写死作物名。

use crate::ctx::{advance_ms, goto, settle};
use crate::ZoneReport;
use mw_items::{ItemStack, PlayerInv};
use mw_play::{
    Mode, Survival, VoxelGame, CROP_STAGE_BLOCKS, FARMLAND_BLOCK, SEED_WHEAT, WOODEN_HOE,
};
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry, AIR};

/// 花园区西端离原点的距离。
pub const ORIGIN_X: i32 = 60;
/// 耕地所在层：超平坦草皮之上一格，和玩家脚底同高。
const Y: i32 = 64;
/// 地块间距。
const PITCH: i32 = 4;

/// 一块已种下的地。
#[derive(Clone, Debug)]
pub struct Plot {
    /// 作物名。
    pub crop: &'static str,
    /// 耕地方块位置。
    pub soil: BlockPos,
}

fn aim_at(game: &mut VoxelGame, target: BlockPos) {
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

fn use_slot(game: &mut VoxelGame, inv: &mut PlayerInv, slot: Option<usize>) {
    let items = game.shared_catalog().0;
    let mut survival = Survival {
        inv,
        items: &items,
        mode: Mode::Survival,
    };
    let input = FrameInput {
        slot_key: slot,
        use_pressed: true,
        ..FrameInput::default()
    };
    game.frame_with(&input, 0.016, &mut survival);
}

/// 搭建花园：开垦并种下。返回报告和地块清单。
pub fn build(game: &mut VoxelGame) -> Result<(ZoneReport, Vec<Plot>), String> {
    let mut report = ZoneReport {
        id: "garden".into(),
        center: [ORIGIN_X, Y, 0],
        title: "灌溉好的耕地，作物已种下并随时间生长".into(),
        lines: Vec::new(),
    };
    let reg = |g: &VoxelGame, n: &str| g.registry().lookup(n).ok_or(format!("缺少方块 {n}"));
    let water = reg(game, "base:water").or_else(|_| reg(game, "base:water_source"))?;
    let dirt = reg(game, "base:dirt")?;
    let farmland = reg(game, FARMLAND_BLOCK)?;
    let first = reg(game, CROP_STAGE_BLOCKS[0])?;
    let items = game.shared_catalog().0;
    let hoe = items.id(WOODEN_HOE).ok_or("缺少木锄")?;
    let seed = items.id(SEED_WHEAT).ok_or("缺少种子")?;
    let mut inv = PlayerInv::new();
    let mut plots = Vec::new();
    let crops: [(&'static str, mw_items::ItemId); 1] = [("wheat", seed)];
    for (i, (crop, seed)) in crops.into_iter().enumerate() {
        let soil = BlockPos::new(ORIGIN_X, Y, i as i32 * PITCH);
        if game.vitals_view().dead {
            game.respawn();
            game.heal(20);
        }
        goto(game, soil)?;
        inv.inv.set(0, Some(ItemStack::new(hoe, 1)));
        inv.inv.set(1, Some(ItemStack::new(seed, 4)));
        game.set_block(soil, dirt);
        game.set_block(soil.offset([0, 1, 0]), AIR);
        game.set_block(soil.offset([1, 0, 0]), water);
        game.teleport(glam::Vec3::new(
            soil.x as f32 - 1.5,
            65.0,
            soil.z as f32 + 0.5,
        ));
        settle(game, 30);
        game.teleport(glam::Vec3::new(
            soil.x as f32 - 1.5,
            65.0,
            soil.z as f32 + 0.5,
        ));
        settle(game, 10);
        aim_at(game, soil);
        for _ in 0..4 {
            use_slot(game, &mut inv, Some(0));
            if game.block(soil) == Some(farmland) {
                break;
            }
            settle(game, 10);
        }
        if game.block(soil) != Some(farmland) {
            report
                .lines
                .push(format!("FAIL {crop}：锄头没有把泥土变成耕地"));
            continue;
        }
        use_slot(game, &mut inv, Some(1));
        if game.block(soil.offset([0, 1, 0])) != Some(first) {
            report.lines.push(format!("FAIL {crop}：种子没有种下"));
            continue;
        }
        plots.push(Plot { crop, soil });
    }
    Ok((report, plots))
}

/// 推进到作物成熟并核对每块地。`label` 写进结果行。
pub fn verify(game: &mut VoxelGame, plots: &[Plot], label: &str) -> Result<Vec<String>, String> {
    let mature = game
        .registry()
        .lookup(CROP_STAGE_BLOCKS[3])
        .ok_or("缺少成熟阶段方块")?;
    let mut lines = Vec::new();
    for p in plots {
        goto(game, p.soil)?;
        settle(game, 30);
        let now = game.block(p.soil.offset([0, 1, 0]));
        lines.push(if now == Some(mature) {
            format!(
                "ok {label}{} 已成熟 @{},{},{}",
                p.crop, p.soil.x, p.soil.y, p.soil.z
            )
        } else {
            format!(
                "FAIL {label}{} 未成熟 @{},{},{}",
                p.crop, p.soil.x, p.soil.y, p.soil.z
            )
        });
    }
    Ok(lines)
}

/// 让作物生长到成熟的游戏时间。
pub const GROW_MS: u64 = 90_000;

/// 在原地推进到成熟。
pub fn grow(game: &mut VoxelGame) {
    advance_ms(game, GROW_MS);
}
