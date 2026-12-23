//! 联机玩家运动状态的断线重连与重启持久化（复用 #2487 `player.motion` 版本化键值约定）。
//!
//! 只保存恢复所需的项目自有字段：版本号、维度、采样时刻、轨迹修订、脚底坐标、视角、
//! 附着空间局部坐标、相对速度与运动约束模式。原空间已移除时绝不把旧局部坐标当主世界坐标。
use super::aboard;
use super::motion::clear;
use super::AuthorityState;
use crate::authority::{Aboard, PlayerPose};
use anyhow::{anyhow, ensure, Result};
use mw_save::StateStore;
use mw_session::PlayerId;
use mw_wire::MotionMode;
use std::collections::BTreeMap;

/// 服务端玩家运动状态域键。
pub(in crate::authority) const PRESENCE_MOTION_DOMAIN: &str = "presence_motion";
/// 持久化记录版本，对齐 #2487 `PLAYER_MOTION_VERSION`。
pub(in crate::authority) const PRESENCE_MOTION_VERSION: u32 = 1;

/// 单个玩家的持久化运动状态。
#[derive(Clone, Debug, PartialEq)]
pub(in crate::authority) struct SavedPresence {
    pub(in crate::authority) version: u32,
    pub(in crate::authority) dim: String,
    pub(in crate::authority) time_ms: u64,
    pub(in crate::authority) seq_version: u64,
    pub(in crate::authority) feet: [f32; 3],
    pub(in crate::authority) yaw: f32,
    pub(in crate::authority) pitch: f32,
    pub(in crate::authority) aboard: Option<Aboard>,
    pub(in crate::authority) rel_vel: [f32; 3],
    pub(in crate::authority) mode: MotionMode,
}

impl SavedPresence {
    /// 编码为单行 `key=value` 文本（同 #2487 风格）。
    fn encode_line(&self, id: PlayerId) -> String {
        let mut parts = vec![
            format!("id={}", id.0),
            format!("v={}", self.version),
            format!("dim={}", self.dim),
            format!("t={}", self.time_ms),
            format!("ver={}", self.seq_version),
            format!("pos={},{},{}", self.feet[0], self.feet[1], self.feet[2]),
            format!("look={},{}", self.yaw, self.pitch),
            format!(
                "vel={},{},{}",
                self.rel_vel[0], self.rel_vel[1], self.rel_vel[2]
            ),
            format!("mode={}", self.mode as u8),
        ];
        if let Some(a) = self.aboard {
            parts.push(format!("space={}", a.space));
            parts.push(format!("local={},{},{}", a.feet[0], a.feet[1], a.feet[2]));
            parts.push(format!("llook={},{}", a.yaw, a.pitch));
        }
        parts.join(" ")
    }

    /// 严格解码单行记录；未知版本、非有限数、缺失必填字段均显式报错。
    fn decode_line(line: &str) -> Result<(PlayerId, Self)> {
        let mut kv: BTreeMap<&str, &str> = BTreeMap::new();
        for tok in line.split_whitespace() {
            let (k, v) = tok
                .split_once('=')
                .ok_or_else(|| anyhow!("presence.motion bad token: {tok}"))?;
            kv.insert(k, v);
        }
        let get = |k: &str| kv.get(k).copied().ok_or_else(|| anyhow!("missing {k}"));
        let id = PlayerId(get("id")?.parse()?);
        let version: u32 = get("v")?.parse()?;
        ensure!(
            version == PRESENCE_MOTION_VERSION,
            "unsupported presence.motion version {version}"
        );
        let dim = get("dim")?.to_owned();
        ensure!(mw_wire::valid_dim_id(&dim), "invalid dim {dim}");
        let time_ms: u64 = get("t")?.parse()?;
        let seq_version: u64 = get("ver")?.parse()?;
        let feet = parse_vec3(get("pos")?)?;
        let [yaw, pitch] = parse_pair(get("look")?)?;
        let rel_vel = parse_vec3(get("vel")?)?;
        let mode = match get("mode")? {
            "0" => MotionMode::Passive,
            "1" => MotionMode::Active,
            "2" => MotionMode::Seated,
            "3" => MotionMode::FreeFloat,
            other => return Err(anyhow!("invalid motion mode {other}")),
        };
        let aboard = match kv.get("space") {
            None => None,
            Some(s) => {
                let space: u32 = s.parse()?;
                let local = parse_vec3(get("local")?)?;
                let [lyaw, lpitch] = parse_pair(get("llook")?)?;
                Some(Aboard {
                    space,
                    feet: local,
                    yaw: lyaw,
                    pitch: lpitch,
                })
            }
        };
        Ok((
            id,
            Self {
                version,
                dim,
                time_ms,
                seq_version,
                feet,
                yaw,
                pitch,
                aboard,
                rel_vel,
                mode,
            },
        ))
    }
}

/// 从 `StateStore` 读取全部已保存的玩家运动记录；缺失则返回空表。
pub(in crate::authority) fn load_all(
    store: &mut dyn StateStore,
) -> Result<BTreeMap<PlayerId, SavedPresence>> {
    let Some(bytes) = store.read_state(PRESENCE_MOTION_DOMAIN)? else {
        return Ok(BTreeMap::new());
    };
    let text = std::str::from_utf8(&bytes).map_err(|_| anyhow!("presence.motion: bad utf8"))?;
    let mut out = BTreeMap::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let (id, rec) = SavedPresence::decode_line(line)?;
        out.insert(id, rec);
    }
    Ok(out)
}

/// 将全部已保存的玩家运动记录原子写入 `StateStore`。
pub(in crate::authority) fn save_all(
    store: &mut dyn StateStore,
    map: &BTreeMap<PlayerId, SavedPresence>,
) -> Result<()> {
    if map.is_empty() {
        return Ok(());
    }
    let mut text = String::new();
    for (&id, rec) in map {
        text.push_str(&rec.encode_line(id));
        text.push('\n');
    }
    store.write_state(PRESENCE_MOTION_DOMAIN, text.as_bytes())?;
    Ok(())
}

/// 在重连/晚加入/重启后安全恢复玩家位姿、相对速度与约束状态。
///
/// - 跨维度记录直接忽略；
/// - 原附着空间仍存在且仍在留人范围内：按**当前**游戏时刻 `now_ms` 重算外层脚底位置；
/// - 原坐席已被他人占用：安全降级为 `Passive` 站立姿态，不踢出他人；
/// - 原附着空间已不存在：返回 `None`，交由上层使用授权的主世界安全地面，绝不把旧局部坐标当主世界坐标。
pub(super) fn resolve_restore(
    st: &AuthorityState,
    ticket: &[u8; 32],
    id: PlayerId,
    saved: &SavedPresence,
    now_ms: u64,
) -> Option<(PlayerPose, [f32; 3], MotionMode, u64)> {
    if saved.dim != st.cur_dim.as_str() {
        return None;
    }
    if let Some(a) = saved.aboard {
        let deck = st.decks.at(a.space, now_ms)?;
        let local = deck.placed.grid.unwind(a.feet.map(f64::from));
        let wrapped = Aboard {
            feet: local.map(|v| v as f32),
            ..a
        };
        if !aboard::held_check(st, &deck, &wrapped) {
            return None;
        }
        let world_feet = deck.placed.point_out(local).map(|v| v as f32);
        let (mode, vel) =
            if saved.mode == MotionMode::Seated && st.decks.seat_taken_by_other(a.space, id) {
                (MotionMode::Passive, [0.0; 3])
            } else {
                (saved.mode, saved.rel_vel)
            };
        let pose = PlayerPose {
            feet: world_feet,
            yaw: saved.yaw,
            pitch: saved.pitch,
            aboard: Some(wrapped),
            lift: None,
            crouching: false,
        };
        return Some((pose, vel, mode, saved.seq_version));
    }
    if !clear(st, ticket, saved.feet, saved.feet) {
        return None;
    }
    let pose = PlayerPose {
        feet: saved.feet,
        yaw: saved.yaw,
        pitch: saved.pitch,
        aboard: None,
        lift: None,
        crouching: false,
    };
    Some((pose, saved.rel_vel, saved.mode, saved.seq_version))
}

fn parse_vec3(raw: &str) -> Result<[f32; 3]> {
    let mut it = raw.split(',');
    let mut next = || -> Result<f32> {
        let v: f32 = it.next().ok_or_else(|| anyhow!("short vec3"))?.parse()?;
        ensure!(v.is_finite(), "non-finite vec3");
        Ok(v)
    };
    let out = [next()?, next()?, next()?];
    ensure!(it.next().is_none(), "extra vec3 component");
    Ok(out)
}

fn parse_pair(raw: &str) -> Result<[f32; 2]> {
    let (a, b) = raw.split_once(',').ok_or_else(|| anyhow!("short pair"))?;
    let (x, y): (f32, f32) = (a.parse()?, b.parse()?);
    ensure!(x.is_finite() && y.is_finite(), "non-finite pair");
    Ok([x, y])
}
