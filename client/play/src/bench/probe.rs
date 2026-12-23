//! 可操作性判定与交互探针：真实 3x3 已加载碰撞 + 已网格化 + 移动/拆建验证。

use crate::game::VoxelGame;
use glam::Vec2;
use mw_player::{FrameInput, MiningEvent, MoveInput};
use mw_world::{BlockId, BlockPos, BlockRegistry, ChunkPos, AIR};

pub const DT: f32 = 1.0 / 60.0;

/// 检查玩家所在区块的 3x3 水平邻域是否均已加载且网格化，且脚下为真实已加载实心方块并落地。
pub fn playable_ready(game: &VoxelGame) -> bool {
    if !game.player().body.on_ground {
        return false;
    }
    let feet = game.player().body.pos;
    let below = BlockPos::new(
        feet.x.floor() as i32,
        (feet.y - 0.1).floor() as i32,
        feet.z.floor() as i32,
    );
    let below_solid = game
        .block(below)
        .and_then(|id| game.registry().def(id))
        .is_some_and(|d| d.solid);
    if !below_solid {
        return false;
    }
    let cc = BlockPos::new(
        feet.x.floor() as i32,
        feet.y.floor() as i32,
        feet.z.floor() as i32,
    )
    .chunk();
    if !game.is_chunk_loaded(below.chunk()) || !game.is_chunk_meshed(below.chunk()) {
        return false;
    }
    for dz in -1..=1 {
        for dx in -1..=1 {
            let p = ChunkPos::new(cc.x + dx, cc.y, cc.z + dz);
            if !game.is_chunk_loaded(p) || !game.is_chunk_meshed(p) {
                return false;
            }
        }
    }
    true
}

/// 检查目标区块集合是否 100% 已加载且已完成网格化（含全空区块）。
pub fn all_targets_ready(game: &VoxelGame, targets: &[ChunkPos]) -> (bool, usize, usize) {
    let mut loaded = 0usize;
    let mut meshed = 0usize;
    for &p in targets {
        if game.is_chunk_loaded(p) {
            loaded += 1;
        }
        if game.is_chunk_meshed(p) {
            meshed += 1;
        }
    }
    let ok = loaded == targets.len() && meshed == targets.len();
    (ok, loaded, meshed)
}

/// 在已就绪地形上验证移动、破坏与放置均能响应。返回 `(moved_dist, broken_pos, placed_pos)`。
pub fn verify_controls(game: &mut VoxelGame) -> Result<(f32, BlockPos, BlockPos), String> {
    let start = game.player().body.pos;
    let move_input = FrameInput {
        movement: MoveInput {
            forward: 1.0,
            ..MoveInput::default()
        },
        ..FrameInput::default()
    };
    let mut moved = 0.0f32;
    for _ in 0..12 {
        game.frame(&move_input, DT);
        let cur = game.player().body.pos;
        let dx = cur.x - start.x;
        let dz = cur.z - start.z;
        moved = (dx * dx + dz * dz).sqrt() as f32;
        if moved >= 0.05 {
            break;
        }
    }
    if moved < 0.05 {
        // 可能正对 1 格台阶，换几个朝向尝试前进。
        let sens = game.player().cfg.sensitivity;
        for _ in 0..4 {
            let turn = FrameInput {
                mouse_delta: Vec2::new(std::f32::consts::FRAC_PI_2 / sens, 0.0),
                ..FrameInput::default()
            };
            game.frame(&turn, DT);
            let s = game.player().body.pos;
            for _ in 0..12 {
                game.frame(&move_input, DT);
                let cur = game.player().body.pos;
                let dx = cur.x - s.x;
                let dz = cur.z - s.z;
                moved = (dx * dx + dz * dz).sqrt() as f32;
                if moved >= 0.05 {
                    break;
                }
            }
            if moved >= 0.05 {
                break;
            }
        }
    }
    if moved < 0.05 {
        return Err(format!("移动探针失败：位移仅 {moved:.4} 格"));
    }

    let broken = break_nearby_block(game)?;
    let placed = place_nearby_block(game)?;
    Ok((moved, broken, placed))
}

/// 寻找准星前方可破坏的已加载实心方块并破坏之。
pub fn break_nearby_block(game: &mut VoxelGame) -> Result<BlockPos, String> {
    let sens = game.player().cfg.sensitivity;
    let pitches = [-0.65f32, -0.9, -0.45, -1.1, -0.2];
    for yaw_step in 0..8 {
        for &pitch in &pitches {
            aim_to(
                game,
                yaw_step as f32 * std::f32::consts::FRAC_PI_4,
                pitch,
                sens,
            );
            let probe = game.frame(&FrameInput::default(), DT);
            let Some(hit) = probe.target else {
                continue;
            };
            let cell = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
            if !game.is_chunk_loaded(cell.chunk()) {
                continue;
            }
            let Some(id) = game.block(cell) else {
                continue;
            };
            let breakable = game
                .registry()
                .def(id)
                .is_some_and(|d| d.solid && d.break_ms != mw_world::block::UNBREAKABLE);
            if !breakable {
                continue;
            }
            let out = game.frame(
                &FrameInput {
                    attack_held: true,
                    creative_break: true,
                    ..FrameInput::default()
                },
                DT,
            );
            if (matches!(out.mining, MiningEvent::Break(_)) || game.block(cell) == Some(AIR))
                && game.block(cell) == Some(AIR)
            {
                return Ok(cell);
            }
        }
    }
    Err("破坏探针失败：附近未找到可破坏的已加载实心方块".to_string())
}

/// 在当前准星附近放置一个方块，返回放置坐标。
pub fn place_nearby_block(game: &mut VoxelGame) -> Result<BlockPos, String> {
    let sens = game.player().cfg.sensitivity;
    let pitches = [-0.65f32, -0.9, -0.45, -1.1, -0.2];
    for yaw_step in 0..8 {
        for &pitch in &pitches {
            aim_to(
                game,
                yaw_step as f32 * std::f32::consts::FRAC_PI_4,
                pitch,
                sens,
            );
            let out = game.frame(
                &FrameInput {
                    slot_key: Some(0),
                    use_pressed: true,
                    ..FrameInput::default()
                },
                DT,
            );
            if let Some(pos) = out.placed {
                if game.block(pos).is_some_and(|b| b != AIR) {
                    return Ok(pos);
                }
            }
        }
    }
    Err("放置探针失败：未能成功放置方块".to_string())
}

/// 检测玩家身体内部是否陷入已加载实心方块或跌出世界底部。
pub fn is_clipping(game: &VoxelGame) -> bool {
    let p = game.player().body.pos;
    if p.y < -64.0 || !p.is_finite() {
        return true;
    }
    for dy in [0.15f32, 1.0f32] {
        let cell = BlockPos::new(
            p.x.floor() as i32,
            (p.y + f64::from(dy)).floor() as i32,
            p.z.floor() as i32,
        );
        if game
            .block(cell)
            .and_then(|id| game.registry().def(id))
            .is_some_and(|d| d.solid)
        {
            return true;
        }
    }
    false
}

/// 检查所有仍处于已加载状态的已确认编辑是否被回滚。
pub fn count_rollbacks(
    game: &VoxelGame,
    edits: &std::collections::HashMap<BlockPos, BlockId>,
) -> usize {
    let mut count = 0usize;
    for (&pos, &expected) in edits {
        if game.is_chunk_loaded(pos.chunk()) {
            if let Some(actual) = game.block(pos) {
                if actual != expected {
                    count += 1;
                }
            }
        }
    }
    count
}

fn aim_to(game: &mut VoxelGame, target_yaw: f32, target_pitch: f32, sens: f32) {
    let cur = game.player().look;
    let dyaw = target_yaw - cur.yaw;
    let dpitch = cur.pitch - target_pitch;
    let inv = if sens.abs() > 1e-9 { 1.0 / sens } else { 0.0 };
    game.frame(
        &FrameInput {
            mouse_delta: Vec2::new(dyaw * inv, dpitch * inv),
            ..FrameInput::default()
        },
        DT,
    );
}

/// 计算把当前朝向转向目标偏航角所需的水平鼠标增量。
pub fn yaw_delta_px(game: &VoxelGame, target_yaw: f32) -> f32 {
    let cur = game.player().look.yaw;
    let mut diff = (target_yaw - cur).rem_euclid(std::f32::consts::TAU);
    if diff > std::f32::consts::PI {
        diff -= std::f32::consts::TAU;
    }
    let sens = game.player().cfg.sensitivity;
    if sens.abs() > 1e-9 {
        diff / sens
    } else {
        0.0
    }
}
