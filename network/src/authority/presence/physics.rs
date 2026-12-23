//! 联机移动的统一物理核验：复用 `mw-physics` 与 `mw-space-walk` 在同一游戏时刻采样参考系、
//! 区分被动滑移 / 主动输入 / 坐席约束 / 自由漂浮，并拒绝越权速度覆盖与过期戳记。
use super::motion::Budget;
use super::AuthorityState;
use mw_physics::{
    frame_accel, frame_sample_for_placed, FrameSample, DEFAULT_BASE_GRAVITY, DEFAULT_DIRECTION,
    FIXED_DT,
};
use mw_wire::{FrameStamp, MotionMode, MotionState, MoveMeta, MAX_REL_SPEED};

/// 允许的客户端时间戳相对服务端时钟的超前容差（毫秒）。
const MAX_FUTURE_MS: u64 = 500;
/// 冰面或低摩擦甲板上允许的最大合法被动滑移速度上限（格/秒），不放宽普通行走额度。
const MAX_PASSIVE_SPEED: f32 = 64.0;
/// 判定主动输入时允许的数值零速容差（格/秒）。
const VEL_EPS: f32 = 0.05;

/// 计算某一维度下指定附着空间（或普通世界）在 `ms` 时刻的权威 [`FrameSample`]。
pub(super) fn sample_frame(st: &AuthorityState, space: Option<u32>, ms: u64) -> FrameSample {
    let g_outer = [
        DEFAULT_DIRECTION[0] * DEFAULT_BASE_GRAVITY,
        DEFAULT_DIRECTION[1] * DEFAULT_BASE_GRAVITY,
        DEFAULT_DIRECTION[2] * DEFAULT_BASE_GRAVITY,
    ];
    let Some(key) = space else {
        return FrameSample::stationary(ms, g_outer);
    };
    if let Some((_, sample)) = st.decks.ring_sample(key, ms) {
        return sample;
    }
    if let Some(sample) = st.decks.craft_sample(key) {
        return sample;
    }
    if let Some(deck) = st.decks.at(key, ms) {
        return frame_sample_for_placed(ms, &deck.placed, g_outer, [0.0; 3], [0.0; 3]);
    }
    FrameSample::stationary(ms, g_outer)
}

/// 核验客户端随移动帧携带的 `(dim, space, time_ms, version)` 元数据。
///
/// 拒绝跨维度同号空间、空间标识不一致、过期时间戳、回退版本及非法/越界相对速度。
pub(super) fn verify_meta(
    cur_dim: &str,
    proposed_space: Option<u32>,
    now_ms: u64,
    last_time_ms: u64,
    last_version: u64,
    meta: &MoveMeta,
) -> Result<(), &'static str> {
    if meta.stamp.check().is_err() || meta.motion.check().is_err() {
        return Err("invalid motion meta");
    }
    if meta.stamp.dim != cur_dim {
        return Err("cross-dimension space mismatch");
    }
    if meta.stamp.space != proposed_space {
        return Err("space id mismatch");
    }
    if meta.stamp.time_ms < last_time_ms {
        return Err("stale motion timestamp");
    }
    if meta.stamp.time_ms > now_ms.saturating_add(MAX_FUTURE_MS) {
        return Err("future motion timestamp");
    }
    if meta.stamp.version < last_version {
        return Err("stale motion version");
    }
    Ok(())
}

/// 核验管道化路径上报携带的元数据：拒绝跨维、空间不一致、非法值及超前时间戳；
/// 若戳记早于当前权威状态（常见于高 RTT 并发在途包），返回 `None` 以忽略旧声明而非断线。
pub(super) fn verify_path_meta<'a>(
    cur_dim: &str,
    proposed_space: Option<u32>,
    now_ms: u64,
    last_time_ms: u64,
    last_version: u64,
    meta: &'a MoveMeta,
) -> Result<Option<&'a MotionState>, &'static str> {
    if meta.stamp.check().is_err() || meta.motion.check().is_err() {
        return Err("invalid motion meta");
    }
    if meta.stamp.dim != cur_dim {
        return Err("cross-dimension space mismatch");
    }
    if meta.stamp.space != proposed_space {
        return Err("space id mismatch");
    }
    if meta.stamp.time_ms > now_ms.saturating_add(MAX_FUTURE_MS) {
        return Err("future motion timestamp");
    }
    if meta.stamp.time_ms < last_time_ms || meta.stamp.version < last_version {
        return Ok(None);
    }
    Ok(Some(&meta.motion))
}

/// 核验客户端声明的运动模式与相对速度未被篡改。
///
/// - `Seated` 只能由服务端真实坐席或显式约束授权；
/// - 非法超速自报（如超过可达包络）直接拒绝，不写入服务端权威状态。
pub(super) fn verify_declared_motion(
    claimed: Option<&MotionState>,
    server_seated: bool,
    free_float: bool,
    creative: bool,
) -> Result<(), &'static str> {
    let Some(m) = claimed else {
        return Ok(());
    };
    if m.mode == MotionMode::Seated && !server_seated {
        return Err("unauthorized seated mode");
    }
    let speed = (m.rel_vel[0].powi(2) + m.rel_vel[1].powi(2) + m.rel_vel[2].powi(2)).sqrt();
    let max_speed = if creative {
        MAX_REL_SPEED
    } else if free_float || m.mode == MotionMode::Passive {
        MAX_PASSIVE_SPEED
    } else {
        55.0
    };
    if !speed.is_finite() || speed > max_speed {
        return Err("unauthorized speed override");
    }
    Ok(())
}

/// 计算单步中合法的被动参考系/惯性滑移位移（不含主动行走输入）。
///
/// 仅使用服务端保存的上一权威速度 `prev_vel` 与权威 `FrameSample` 计算，
/// 不采信客户端自报惯性。主动行走速度不滚雪球成为下帧免费被动额度，
/// 仅在 `Passive` / `FreeFloat` 状态或存在非零参考系切向加速度时抵扣。
pub(super) fn passive_drift(
    sample: &FrameSample,
    pos_local: [f32; 3],
    prev_vel: [f32; 3],
    prev_mode: MotionMode,
    dt: f32,
) -> [f32; 3] {
    if !dt.is_finite() || dt <= 0.0 {
        return [0.0; 3];
    }
    let step_dt = f64::from(dt).min(0.35);
    let p = pos_local.map(f64::from);
    let coasting = matches!(prev_mode, MotionMode::Passive | MotionMode::FreeFloat);
    let v = if coasting {
        prev_vel.map(f64::from)
    } else {
        [0.0; 3]
    };
    let a = frame_accel(sample, p, v);
    let has_vel = coasting && prev_vel.iter().any(|c| c.abs() > VEL_EPS);
    let has_tangent_accel = a[0].hypot(a[2]) > f64::from(VEL_EPS);
    if !has_vel && !has_tangent_accel {
        return [0.0; 3];
    }
    let steps = ((step_dt / FIXED_DT).ceil() as u32).clamp(1, 48);
    let sub_dt = step_dt / f64::from(steps);
    let mut cur_v = v;
    let mut drift = [0.0f64; 3];
    for _ in 0..steps {
        let a_sub = frame_accel(
            sample,
            [p[0] + drift[0], p[1] + drift[1], p[2] + drift[2]],
            cur_v,
        );
        // 仅累加水平切向惯性位移；竖直自由落体仍由 Budget 的下落上限严格管控。
        for i in [0, 2] {
            cur_v[i] = (cur_v[i] + a_sub[i] * sub_dt)
                .clamp(-f64::from(MAX_PASSIVE_SPEED), f64::from(MAX_PASSIVE_SPEED));
            drift[i] += cur_v[i] * sub_dt;
        }
    }
    drift.map(|d| d as f32)
}

/// 在主动预算基础上扣除经服务端确认的合法被动滑移部分，不全局放宽限速。
pub(super) fn consume_with_passive(
    budget: &Budget,
    ms: u64,
    way: [f32; 3],
    passive: [f32; 3],
    creative: bool,
) -> Option<Budget> {
    consume_with_passive_capped(budget, ms, way, passive, creative, 22.)
}

/// 计算剔除同向合法被动滑移后的主动位移分量；反向或超出的部分全额保留，竖直方向不抵扣。
fn active_way(way: [f32; 3], passive: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| {
        if i == 1 {
            return way[i];
        }
        if way[i] * passive[i] > 0.0 {
            let cut = passive[i].abs().min(way[i].abs());
            way[i] - cut * way[i].signum()
        } else {
            way[i]
        }
    })
}

/// 同 [`consume_with_passive`]，允许收紧主动水平速度上限（如低饱食禁疾跑）。
pub(super) fn consume_with_passive_capped(
    budget: &Budget,
    ms: u64,
    way: [f32; 3],
    passive: [f32; 3],
    creative: bool,
    horiz_cap: f32,
) -> Option<Budget> {
    if passive == [0.0; 3] {
        return budget.consume_capped(ms, [0.0; 3], way, creative, horiz_cap);
    }
    let active = active_way(way, passive);
    budget.consume_capped(ms, [0.0; 3], active, creative, horiz_cap)
}

/// 按实测位移与约束状态推导服务端权威的运动模式和局部速度。
pub(super) fn infer_motion(
    seated: bool,
    free_float: bool,
    way: [f32; 3],
    passive: [f32; 3],
    dt: f32,
) -> (MotionMode, [f32; 3]) {
    let valid_dt = dt.is_finite() && dt > 1e-4;
    let vel = if valid_dt {
        way.map(|d| (d / dt).clamp(-MAX_REL_SPEED, MAX_REL_SPEED))
    } else {
        [0.0; 3]
    };
    if seated {
        return (MotionMode::Seated, [0.0; 3]);
    }
    if free_float {
        return (MotionMode::FreeFloat, vel);
    }
    // 复用 consume_with_passive_capped 的同向抵扣规则：受摩擦减速、幅度未超被动包络的滑移仍算 Passive。
    let active = active_way(way, passive);
    let active_delta = active[0].hypot(active[2]);
    // active_delta 与 way[1] 都是 dt 秒内的位移（格），须与 VEL_EPS * dt 比较以保持量纲一致。
    let eps = if valid_dt { VEL_EPS * dt } else { 0.0 };
    let mode = if !(active_delta <= eps && active[1].abs() <= eps) {
        MotionMode::Active
    } else {
        MotionMode::Passive
    };
    (mode, vel)
}

/// 构造服务端回执携带的权威 [`MoveMeta`]。
pub(super) fn server_meta(
    dim: &str,
    space: Option<u32>,
    now_ms: u64,
    version: u64,
    mode: MotionMode,
    rel_vel: [f32; 3],
) -> MoveMeta {
    MoveMeta {
        stamp: FrameStamp::new(dim, space, now_ms, version),
        motion: MotionState {
            mode,
            rel_vel: rel_vel.map(|v| v.clamp(-MAX_REL_SPEED, MAX_REL_SPEED)),
            constraint_active: mode == MotionMode::Seated,
        },
    }
}
