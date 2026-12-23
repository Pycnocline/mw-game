//! 普通世界与附着空间玩家的运动状态持久化记录（`WorldMeta::records["player.motion"]`）。
//!
//! 只记录恢复所需的项目自有数据与版本号；不写入图形句柄、进程指针或物理库内部状态。
//! 缺失 `player.motion` 的旧存档按 `records["player"]` 位置迁移，速度显式置零并标记未恢复字段。
use glam::{DVec3, Vec3};
use mw_player::{Carried, Look};
use std::collections::BTreeMap;

/// 元数据记录键。
pub const PLAYER_MOTION_KEY: &str = "player.motion";
/// 当前版本。
pub const PLAYER_MOTION_VERSION: u32 = 1;

/// 玩家运动状态存档记录。
#[derive(Clone, Debug)]
pub struct PlayerMotionSave {
    /// 版本号（写出恒为 [`PLAYER_MOTION_VERSION`]）。
    pub version: u32,
    /// 所属维度稳定标识。
    pub dim: String,
    /// 所在附着空间编号（普通世界为 `None`）。
    pub space: Option<u32>,
    /// 采样游戏时刻（整数毫秒）。
    pub time_ms: u64,
    /// 位置、上一帧位置、速度与朝向（处于空间中时为局部格子坐标）。
    pub carried: Carried,
    /// 是否着地。
    pub on_ground: bool,
    /// 是否蹲伏。
    pub crouching: bool,
    /// 参考系标识（`"overworld"`、`"ring"` 或 `"vehicle"`）。
    pub frame: String,
    /// 脚下稳定材质标识（如 `"base:ice"`）。
    pub material: Option<String>,
    /// 本次读取是否来自旧 `records["player"]` 迁移。
    pub migrated_from_legacy: bool,
    /// 旧档迁移时无法恢复、已置缺省值的字段名。
    #[allow(dead_code)]
    pub unrecovered_fields: Vec<String>,
}

impl PlayerMotionSave {
    /// 编码为单行 `key=value` 文本（随 `world.txt` 元数据原子提交）。
    #[must_use]
    pub fn encode(&self) -> String {
        let mut parts = vec![
            format!("v={}", self.version),
            format!("dim={}", self.dim),
            format!("t={}", self.time_ms),
            format!(
                "pos={},{},{}",
                self.carried.pos.x, self.carried.pos.y, self.carried.pos.z
            ),
            format!(
                "prev={},{},{}",
                self.carried.previous.x, self.carried.previous.y, self.carried.previous.z
            ),
            format!(
                "vel={},{},{}",
                self.carried.vel.x, self.carried.vel.y, self.carried.vel.z
            ),
            format!("look={},{}", self.carried.look.yaw, self.carried.look.pitch),
            format!("ground={}", u8::from(self.on_ground)),
            format!("crouch={}", u8::from(self.crouching)),
            format!("frame={}", self.frame),
        ];
        if let Some(space) = self.space {
            parts.push(format!("space={space}"));
        }
        if let Some(mat) = &self.material {
            if !mat.is_empty() {
                parts.push(format!("mat={mat}"));
            }
        }
        parts.join(" ")
    }

    /// 严格解码 `player.motion`；未知版本、非有限数、缺失必填字段均显式报错。
    pub fn decode(text: &str) -> Result<Self, String> {
        let mut kv: BTreeMap<&str, &str> = BTreeMap::new();
        for token in text.split_whitespace() {
            let (k, v) = token
                .split_once('=')
                .ok_or_else(|| format!("player.motion 字段格式非法：{token}"))?;
            kv.insert(k, v);
        }
        let version: u32 = kv
            .get("v")
            .ok_or("player.motion 缺少版本号 v")?
            .parse()
            .map_err(|_| "player.motion 版本号非法")?;
        if version != PLAYER_MOTION_VERSION {
            return Err(format!("不支持的 player.motion 版本 {version}"));
        }
        let dim = (*kv.get("dim").ok_or("player.motion 缺少 dim")?).to_owned();
        if dim.is_empty() {
            return Err("player.motion dim 不能为空".into());
        }
        let time_ms: u64 = kv
            .get("t")
            .ok_or("player.motion 缺少 t")?
            .parse()
            .map_err(|_| "player.motion 时间戳非法")?;
        let pos = parse_vec3(kv.get("pos").ok_or("player.motion 缺少 pos")?, "pos")?;
        let previous = match kv.get("prev") {
            Some(s) => parse_vec3(s, "prev")?,
            None => pos,
        };
        let vel = parse_vec3(kv.get("vel").ok_or("player.motion 缺少 vel")?, "vel")?.as_vec3();
        let [yaw, pitch] = parse_pair(kv.get("look").ok_or("player.motion 缺少 look")?, "look")?;
        let on_ground = parse_flag(
            kv.get("ground").ok_or("player.motion 缺少 ground")?,
            "ground",
        )?;
        let crouching = parse_flag(
            kv.get("crouch").ok_or("player.motion 缺少 crouch")?,
            "crouch",
        )?;
        let frame = kv
            .get("frame")
            .map_or_else(|| "overworld".to_owned(), |s| (*s).to_owned());
        let space = match kv.get("space") {
            Some(s) => Some(s.parse().map_err(|_| "player.motion space 编号非法")?),
            None => None,
        };
        let material = kv.get("mat").map(|s| (*s).to_owned());
        Ok(Self {
            version,
            dim,
            space,
            time_ms,
            carried: Carried {
                pos,
                previous,
                vel,
                look: Look { yaw, pitch },
            },
            on_ground,
            crouching,
            frame,
            material,
            migrated_from_legacy: false,
            unrecovered_fields: Vec::new(),
        })
    }

    /// 由旧存档只有 `records["player"]` 位置时迁入统一结构（幂等）。
    #[must_use]
    pub fn from_legacy_feet(dim: &str, feet: DVec3) -> Self {
        Self {
            version: PLAYER_MOTION_VERSION,
            dim: dim.to_owned(),
            space: None,
            time_ms: 0,
            carried: Carried {
                pos: feet,
                previous: feet,
                vel: Vec3::ZERO,
                look: Look {
                    yaw: 0.0,
                    pitch: 0.0,
                },
            },
            on_ground: false,
            crouching: false,
            frame: "overworld".to_owned(),
            material: None,
            migrated_from_legacy: true,
            unrecovered_fields: vec!["vel".into(), "look".into(), "contact".into()],
        }
    }
}

/// 位置按双精度读，速度读出后再收成单精度。
fn parse_vec3(raw: &str, field: &str) -> Result<DVec3, String> {
    let mut it = raw.split(',');
    let mut next = || -> Result<f64, String> {
        let v: f64 = it
            .next()
            .ok_or_else(|| format!("player.motion {field} 缺少分量"))?
            .parse()
            .map_err(|_| format!("player.motion {field} 数值非法"))?;
        if !v.is_finite() {
            return Err(format!("player.motion {field} 含非有限数"));
        }
        Ok(v)
    };
    let v = DVec3::new(next()?, next()?, next()?);
    if it.next().is_some() {
        return Err(format!("player.motion {field} 分量过多"));
    }
    Ok(v)
}

fn parse_pair(raw: &str, field: &str) -> Result<[f32; 2], String> {
    let (a, b) = raw
        .split_once(',')
        .ok_or_else(|| format!("player.motion {field} 缺少分量"))?;
    let x: f32 = a
        .parse()
        .map_err(|_| format!("player.motion {field} 数值非法"))?;
    let y: f32 = b
        .parse()
        .map_err(|_| format!("player.motion {field} 数值非法"))?;
    if !x.is_finite() || !y.is_finite() {
        return Err(format!("player.motion {field} 含非有限数"));
    }
    Ok([x, y])
}

fn parse_flag(raw: &str, field: &str) -> Result<bool, String> {
    match raw {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err(format!("player.motion {field} 布尔标记非法")),
    }
}

impl crate::VoxelGame {
    /// 采集当前玩家运动状态快照供同批次写入 `world.txt`。
    pub(crate) fn capture_player_motion(
        &self,
        active_dim: &mw_worldgen::dimension::DimensionId,
        is_single_dim: bool,
    ) -> PlayerMotionSave {
        use mw_world::BlockRegistry;
        let feet = self.player.body.pos;
        let (space_key, frame_name, mat_under) = if is_single_dim {
            let (sp, frame, mat) = self.dim.spaces.motion_context();
            let mat = if sp.is_some() {
                mat
            } else {
                let under = (feet - glam::DVec3::Y * 0.05).floor().as_ivec3();
                self.block(mw_world::BlockPos::new(under.x, under.y, under.z))
                    .and_then(|id| self.registry.def(id).map(|d| d.name.clone()))
            };
            (sp, frame.to_owned(), mat)
        } else {
            (None, "overworld".to_owned(), None)
        };
        PlayerMotionSave {
            version: PLAYER_MOTION_VERSION,
            dim: active_dim.as_str().to_owned(),
            space: space_key,
            time_ms: self.dim.simulation.now_ms(),
            carried: Carried {
                pos: feet,
                previous: self.player.previous(),
                vel: self.player.body.vel,
                look: self.player.look,
            },
            on_ground: self.player.body.on_ground,
            crouching: self.player.body.crouching,
            frame: frame_name,
            material: mat_under,
            migrated_from_legacy: false,
            unrecovered_fields: Vec::new(),
        }
    }
}
