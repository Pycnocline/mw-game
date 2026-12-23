//! 大环运动状态的版本化存档类型、编码与旧档脱困保护（决策 0011 §5.2）。
//!
//! - 当前格式版本为 [`RING_NOTE_VERSION`]（`2`），保留非零速度、前一帧位置、接触/蹲伏、
//!   参考系、脚下稳定材质名、显式附着约束、外层重力、物理子步余量、采样时刻、维度与未知扩展行。
//! - 无 `version` 行的旧记录（`#2079` 格式）由 [`decode_ring_state`](crate::decode_ring_state) 迁移，
//!   并在外甲板或低转速时经 [`legacy_ring_recovery`] 生成零冲量柔和安全绳与提示。
use crate::habitat_constraint::{ConstraintKind, SurfaceConstraint};
use crate::ring::Ring;
use mw_motion::{Seat, Time};
use mw_player::Carried;
use mw_ring::{RingShape, Zone};

/// 当前大环运动状态附加数据的版本号。
pub const RING_NOTE_VERSION: u32 = 2;

/// 旧档外甲板脱困安全绳的柔和法向拉回加速度（格/秒²，零瞬时冲量）。
const LEGACY_OUTER_PULL: f64 = 8.0;
/// 旧档低转速环脱困安全绳的柔和法向拉回加速度（格/秒²，零瞬时冲量）。
const LEGACY_LOW_SPIN_PULL: f64 = 4.0;
/// 判定旧档为低转速环的离心加速度阈值（格/秒²）。
const LOW_SPIN_ACCEL_THRESHOLD: f64 = 0.1;

/// 解析大环运动状态时的显式错误（拒绝静默覆盖或归零损坏记录）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RingDecodeError {
    /// 不是有效的 UTF-8 文本。
    InvalidUtf8,
    /// 不支持的版本号。
    UnknownVersion(u32),
    /// 缺少必需字段。
    MissingField(&'static str),
    /// 数值格式非法或数量不匹配。
    InvalidNumber(&'static str),
    /// 出现 `NaN` 或无穷大。
    NonFinite(&'static str),
    /// 旋转驱动参数非法。
    InvalidDrive(String),
    /// 显式约束参数非法。
    InvalidConstraint,
    /// 维度标识不匹配（防止相同空间编号跨维度附着）。
    DimensionMismatch {
        /// 当前宿主维度。
        expected: String,
        /// 存档中记录的维度。
        found: String,
    },
}

impl std::fmt::Display for RingDecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidUtf8 => write!(f, "大环存档不是有效 UTF-8"),
            Self::UnknownVersion(v) => write!(f, "不支持的大环存档版本 {v}"),
            Self::MissingField(k) => write!(f, "大环存档缺少字段 {k}"),
            Self::InvalidNumber(k) => write!(f, "大环存档字段 {k} 数值非法"),
            Self::NonFinite(k) => write!(f, "大环存档字段 {k} 含非有限数"),
            Self::InvalidDrive(e) => write!(f, "大环驱动参数非法：{e}"),
            Self::InvalidConstraint => write!(f, "大环约束参数非法"),
            Self::DimensionMismatch { expected, found } => {
                write!(f, "大环维度不匹配：期望 {expected}，存档为 {found}")
            }
        }
    }
}

impl std::error::Error for RingDecodeError {}

/// 可持久化的大环玩家完整运动状态。
#[derive(Clone, Debug)]
pub struct SavedRingPlayer {
    /// 位置、上一帧位置、局部速度与朝向。
    pub carried: Carried,
    /// 是否处于受压支撑/站立状态。
    pub on_ground: bool,
    /// 是否处于蹲伏姿态。
    pub crouching: bool,
    /// 速度与位置所属参考系标识（默认 `"ring"`）。
    pub frame: String,
    /// 脚下稳定材质标识（如 `"base:stone"`）。
    pub material: Option<String>,
    /// 显式可移除附着约束（如磁力靴或安全绳）。
    pub constraint: Option<SurfaceConstraint>,
    /// 外层世界重力加速度（真空站为 `[0.0; 3]`）。
    pub external_gravity: [f64; 3],
    /// `120 Hz` 物理子步余量（秒）。
    pub substep_accum: f32,
}

impl SavedRingPlayer {
    /// 从 [`Carried`] 构造默认玩家运动记录。
    #[must_use]
    pub fn from_carried(carried: Carried) -> Self {
        Self {
            carried,
            on_ground: false,
            crouching: false,
            frame: "ring".to_owned(),
            material: None,
            constraint: None,
            external_gravity: [0.0; 3],
            substep_accum: 0.0,
        }
    }
}

/// 大环完整存档记录。
#[derive(Clone, Debug)]
pub struct RingSaveState {
    /// 存档格式版本号（新写出恒为 [`RING_NOTE_VERSION`]）。
    pub version: u32,
    /// 摆放与旋转驱动。
    pub ring: Ring,
    /// 保存时刻的游戏时间（整数毫秒）。
    pub time_ms: Option<u64>,
    /// 所属维度稳定标识。
    pub dim: Option<String>,
    /// 站在此大环上的玩家运动状态。
    pub player: Option<SavedRingPlayer>,
    /// 未识别的附加行，原样保留（`forge` 归属行由 `mw-forge-ring` 独立管理）。
    pub extensions: Vec<String>,
    /// 本次读取是否由无版本号的旧档迁移而来。
    pub migrated_from_legacy: bool,
    /// 旧档迁移中无法恢复、已显式置缺省值的字段名列表。
    pub unrecovered_fields: Vec<String>,
}

impl RingSaveState {
    /// 校验存档维度与当前宿主维度一致；未记录维度的旧档放行。
    pub fn check_dim(&self, expected: &str) -> Result<(), RingDecodeError> {
        if let Some(found) = &self.dim {
            if !found.is_empty() && found != expected {
                return Err(RingDecodeError::DimensionMismatch {
                    expected: expected.to_owned(),
                    found: found.clone(),
                });
            }
        }
        Ok(())
    }
}

/// 旧档大环安全脱困原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LegacyRecoveryReason {
    /// 玩家位于纯旋转无法提供法向支持的外甲板。
    OuterDeck,
    /// 大环转速过低或已静止，离心载荷不足。
    LowSpin,
}

/// 旧档大环脱困保护结果（零冲量柔和安全绳 + 提示文案）。
#[derive(Clone, Debug, PartialEq)]
pub struct LegacyRecovery {
    /// 触发脱困保护的原因。
    pub reason: LegacyRecoveryReason,
    /// 向玩家展示的柔和提示。
    pub warning: String,
    /// 一次性柔和脱困安全绳约束（不施加瞬时速度冲量、不伪造重力）。
    pub tether: SurfaceConstraint,
}

/// 检测旧档玩家是否位于外甲板或低转速大环，并返回零冲量脱困保护。
#[must_use]
pub fn legacy_ring_recovery(ring: &Ring, player: &Carried, time_ms: u64) -> Option<LegacyRecovery> {
    legacy_ring_recovery_for(RingShape::legacy(), ring, player, time_ms)
}

/// 按指定环形状检测旧档玩家是否位于外甲板或低转速大环，并返回零冲量脱困保护。
#[must_use]
pub fn legacy_ring_recovery_for(
    shape: RingShape,
    ring: &Ring,
    player: &Carried,
    time_ms: u64,
) -> Option<LegacyRecovery> {
    let now = Time::from_ms(i64::try_from(time_ms).unwrap_or(i64::MAX));
    if shape.zone(f64::from(player.pos.z)) == Zone::Outer {
        return Some(LegacyRecovery {
            reason: LegacyRecoveryReason::OuterDeck,
            warning: "检测到旧存档玩家位于外甲板：已启用柔和安全绳辅助，请返回内甲板或手动解除"
                .into(),
            tether: SurfaceConstraint::tether(LEGACY_OUTER_PULL, Some(12.0), 0.75),
        });
    }
    let omega_z = ring
        .frame_sample_for(shape, now, [0.0; 3])
        .map_or(0.0, |(_, s)| s.spin_local[2]);
    let accel = omega_z * omega_z * shape.inner_deck_radius();
    if accel < LOW_SPIN_ACCEL_THRESHOLD {
        return Some(LegacyRecovery {
            reason: LegacyRecoveryReason::LowSpin,
            warning: "检测到旧存档大环转速过低（接近失重）：已启用柔和安全绳辅助，可手动解除"
                .into(),
            tether: SurfaceConstraint::tether(LEGACY_LOW_SPIN_PULL, Some(8.0), 0.75),
        });
    }
    None
}

/// 将完整大环状态编码为版本化文本字节（始终写入 [`RING_NOTE_VERSION`]）。
#[must_use]
pub fn encode_ring_state(state: &RingSaveState) -> Vec<u8> {
    let Seat { at, turn } = state.ring.seat;
    let d = state.ring.drive.state();
    let mut text = format!(
        "version {RING_NOTE_VERSION}\nseat {} {}\ndrive {} {} {} {} {} {}\n",
        join(&at),
        join(&turn.0),
        d.start_ms,
        d.over_ms,
        d.from,
        d.rate,
        d.target,
        d.to
    );
    if let Some(t) = state.time_ms {
        text += &format!("time_ms {t}\n");
    }
    if let Some(dim) = &state.dim {
        if !dim.is_empty() {
            text += &format!("dim {dim}\n");
        }
    }
    if let Some(p) = &state.player {
        let feet = p.carried.pos.as_dvec3().to_array();
        let prev = p.carried.previous.as_dvec3().to_array();
        let vel = p.carried.vel.as_dvec3().to_array();
        let look = [p.carried.look.yaw, p.carried.look.pitch].map(f64::from);
        text += &format!("player {} {}\n", join(&feet), join(&look));
        text += &format!("player_prev {}\n", join(&prev));
        text += &format!("player_vel {}\n", join(&vel));
        text += &format!(
            "player_state {} {}\n",
            u8::from(p.on_ground),
            u8::from(p.crouching)
        );
        let frame = if p.frame.is_empty() { "ring" } else { &p.frame };
        text += &format!("player_frame {frame}\n");
        if let Some(mat) = &p.material {
            if !mat.is_empty() {
                text += &format!("player_mat {mat}\n");
            }
        }
        if let Some(c) = p.constraint {
            let kind = match c.kind {
                ConstraintKind::MagBoots => "mag_boots",
                ConstraintKind::Tether => "tether",
            };
            let max = c.max_accel.map_or_else(|| "none".into(), |v| v.to_string());
            text += &format!(
                "constraint {kind} {} {} {max} {}\n",
                u8::from(c.powered),
                c.pull_accel,
                c.reach
            );
        }
        text += &format!("ext_gravity {}\n", join(&p.external_gravity));
        text += &format!("substep {}\n", p.substep_accum);
    }
    for line in &state.extensions {
        if !line.is_empty() {
            text += line;
            text.push('\n');
        }
    }
    text.into_bytes()
}

fn join(v: &[f64]) -> String {
    v.iter().map(f64::to_string).collect::<Vec<_>>().join(" ")
}
