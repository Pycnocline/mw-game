//! 权威受力请求队列与幂等结算器。
//!
//! 遵循决策 0011 第六节：
//! - 模组不能直接覆写其他对象位姿，所有 [`ForceRequest`] 经权威世界验权后入队。
//! - 一次性 `Impulse` 按 `(caller_pack, op_seq)` 去重，重复重发不再叠加。
//! - 持续 `Force` 按 `(caller_pack, op_seq)` 去重，仅在 `[start_ms, expires_at_ms)` 内生效。
//! - 结算顺序严格按 `(time_ms, source_order, op_seq)` 稳定排序，与调度分段方式无关。
use crate::{ForceRequest, PhysicsError};
use std::collections::{BTreeMap, BTreeSet};

/// 权威世界的施力权限与目标质量查询接口。
pub trait ForceAuthority {
    /// 返回目标物体当前质量（正有限值）；若调用方无权施力或目标已失效则返回 `None`。
    fn authorize_and_mass(&self, target_id: u64, caller_pack: &str) -> Option<f64>;
}

/// 单个目标在一次物理步内的受力结算结果。
#[derive(Clone, Debug, PartialEq)]
pub struct ForceSettlement {
    /// 目标物体标识。
    pub target_id: u64,
    /// 本步合计施加的线冲量（质量 × 格/秒）。
    pub impulse_local: [f64; 3],
    /// 本步产生的速度增量（格/秒），等于 `impulse_local / mass`。
    pub delta_vel_local: [f64; 3],
    /// 本步实际生效的操作键 `(caller_pack, op_seq)`，按结算顺序排列。
    pub applied_ops: Vec<(String, u64)>,
    /// 结算时因无权限或目标失效被拒的操作 `(caller_pack, op_seq, error)`。
    pub rejected: Vec<(String, u64, PhysicsError)>,
}

#[derive(Clone, Debug)]
struct QueuedImpulse {
    time_ms: u64,
    source_order: u64,
    op_seq: u64,
    target_id: u64,
    caller_pack: String,
    impulse_local: [f64; 3],
}

#[derive(Clone, Debug)]
struct ActiveForce {
    start_ms: u64,
    expires_at_ms: u64,
    source_order: u64,
    op_seq: u64,
    target_id: u64,
    caller_pack: String,
    force_local: [f64; 3],
}

/// 权威受力请求队列：负责验权、幂等去重、有效期裁剪与稳定排序结算。
#[derive(Clone, Debug, Default)]
pub struct ForceQueue {
    seen_impulses: BTreeSet<(String, u64)>,
    seen_forces: BTreeSet<(String, u64)>,
    pending_impulses: Vec<QueuedImpulse>,
    active_forces: Vec<ActiveForce>,
}

impl ForceQueue {
    /// 创建空请求队列。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 提交一条受力请求。首次接收入队返回 `Ok(true)`，幂等重发忽略并返回 `Ok(false)`。
    ///
    /// # Errors
    ///
    /// 字段非法返回 [`PhysicsError::InvalidValue`]；无权限或目标失效返回
    /// [`PhysicsError::PermissionDeniedOrStale`]。
    pub fn submit(
        &mut self,
        time_ms: u64,
        source_order: u64,
        request: ForceRequest,
        authority: &dyn ForceAuthority,
    ) -> Result<bool, PhysicsError> {
        match request {
            ForceRequest::Impulse {
                target_id,
                caller_pack,
                op_seq,
                at_local,
                impulse_local,
            } => {
                validate_common(&caller_pack, at_local, impulse_local)?;
                if authority
                    .authorize_and_mass(target_id, &caller_pack)
                    .is_none()
                {
                    return Err(PhysicsError::PermissionDeniedOrStale(target_id));
                }
                if !self.seen_impulses.insert((caller_pack.clone(), op_seq)) {
                    return Ok(false);
                }
                self.pending_impulses.push(QueuedImpulse {
                    time_ms,
                    source_order,
                    op_seq,
                    target_id,
                    caller_pack,
                    impulse_local: impulse_local.map(f64::from),
                });
                Ok(true)
            }
            ForceRequest::Force {
                target_id,
                caller_pack,
                op_seq,
                start_ms,
                expires_at_ms,
                at_local,
                force_local,
            } => {
                validate_common(&caller_pack, at_local, force_local)?;
                if expires_at_ms <= start_ms {
                    return Err(PhysicsError::InvalidValue(
                        "持续力有效期必须满足 expires_at_ms > start_ms".into(),
                    ));
                }
                if authority
                    .authorize_and_mass(target_id, &caller_pack)
                    .is_none()
                {
                    return Err(PhysicsError::PermissionDeniedOrStale(target_id));
                }
                if !self.seen_forces.insert((caller_pack.clone(), op_seq)) {
                    return Ok(false);
                }
                self.active_forces.push(ActiveForce {
                    start_ms,
                    expires_at_ms,
                    source_order,
                    op_seq,
                    target_id,
                    caller_pack,
                    force_local: force_local.map(f64::from),
                });
                Ok(true)
            }
        }
    }

    /// 结算半开时间区间 `[step_start_s, step_end_s)`（秒）内的冲量与持续力。
    ///
    /// 冲量按 `(time_ms, source_order, op_seq)` 排序后结算，并在结算前二次验权；
    /// 持续力按与 `[start_ms / 1000, expires_at_ms / 1000)` 的重叠时长积分，
    /// 保证不同调度分段得到一致的总冲量与速度增量。
    ///
    /// # Errors
    ///
    /// 区间非有限或逆序时返回 [`PhysicsError::InvalidValue`]。
    pub fn settle_interval(
        &mut self,
        step_start_s: f64,
        step_end_s: f64,
        authority: &dyn ForceAuthority,
    ) -> Result<Vec<ForceSettlement>, PhysicsError> {
        if !step_start_s.is_finite()
            || !step_end_s.is_finite()
            || step_start_s < 0.0
            || step_end_s < step_start_s
        {
            return Err(PhysicsError::InvalidValue(
                "结算区间必须为非负有限值且满足 step_end_s >= step_start_s".into(),
            ));
        }
        let mut by_target: BTreeMap<u64, ForceSettlement> = BTreeMap::new();
        self.pending_impulses.sort_by(|a, b| {
            (a.time_ms, a.source_order, a.op_seq).cmp(&(b.time_ms, b.source_order, b.op_seq))
        });
        let mut kept_impulses = Vec::new();
        for item in self.pending_impulses.drain(..) {
            let t_s = item.time_ms as f64 / 1000.0;
            if t_s < step_end_s || (step_end_s == step_start_s && t_s == step_start_s) {
                apply_impulse(
                    &mut by_target,
                    authority,
                    item.target_id,
                    &item.caller_pack,
                    item.op_seq,
                    item.impulse_local,
                );
            } else {
                kept_impulses.push(item);
            }
        }
        self.pending_impulses = kept_impulses;

        self.active_forces.sort_by(|a, b| {
            (a.start_ms, a.source_order, a.op_seq).cmp(&(b.start_ms, b.source_order, b.op_seq))
        });
        let mut kept_forces = Vec::new();
        for f in self.active_forces.drain(..) {
            let start_s = f.start_ms as f64 / 1000.0;
            let exp_s = f.expires_at_ms as f64 / 1000.0;
            let overlap = (step_end_s.min(exp_s) - step_start_s.max(start_s)).max(0.0);
            if overlap > 0.0 {
                let impulse = [
                    f.force_local[0] * overlap,
                    f.force_local[1] * overlap,
                    f.force_local[2] * overlap,
                ];
                apply_impulse(
                    &mut by_target,
                    authority,
                    f.target_id,
                    &f.caller_pack,
                    f.op_seq,
                    impulse,
                );
            }
            if step_end_s < exp_s {
                kept_forces.push(f);
            }
        }
        self.active_forces = kept_forces;
        Ok(by_target.into_values().collect())
    }

    /// 待结算的一次性冲量数。
    #[must_use]
    pub fn pending_impulse_count(&self) -> usize {
        self.pending_impulses.len()
    }

    /// 当前活跃（未到期）的持续力数。
    #[must_use]
    pub fn active_force_count(&self) -> usize {
        self.active_forces.len()
    }
}

fn apply_impulse(
    by_target: &mut BTreeMap<u64, ForceSettlement>,
    authority: &dyn ForceAuthority,
    target_id: u64,
    caller_pack: &str,
    op_seq: u64,
    impulse: [f64; 3],
) {
    let entry = by_target
        .entry(target_id)
        .or_insert_with(|| ForceSettlement {
            target_id,
            impulse_local: [0.0; 3],
            delta_vel_local: [0.0; 3],
            applied_ops: Vec::new(),
            rejected: Vec::new(),
        });
    let Some(mass) = authority.authorize_and_mass(target_id, caller_pack) else {
        entry.rejected.push((
            caller_pack.to_owned(),
            op_seq,
            PhysicsError::PermissionDeniedOrStale(target_id),
        ));
        return;
    };
    for ((imp, dv), &add) in entry
        .impulse_local
        .iter_mut()
        .zip(&mut entry.delta_vel_local)
        .zip(&impulse)
    {
        *imp += add;
        *dv += add / mass;
    }
    entry.applied_ops.push((caller_pack.to_owned(), op_seq));
}

fn validate_common(
    caller_pack: &str,
    at_local: Option<[f32; 3]>,
    vec: [f32; 3],
) -> Result<(), PhysicsError> {
    if caller_pack.is_empty() || caller_pack.trim() != caller_pack {
        return Err(PhysicsError::InvalidValue(
            "调用方包标识不能为空或包含首尾空白".into(),
        ));
    }
    if let Some(p) = at_local {
        if !p.iter().all(|c| c.is_finite()) {
            return Err(PhysicsError::InvalidValue("作用点包含非有限数值".into()));
        }
    }
    if !vec.iter().all(|c| c.is_finite()) {
        return Err(PhysicsError::InvalidValue("受力向量包含非有限数值".into()));
    }
    Ok(())
}
