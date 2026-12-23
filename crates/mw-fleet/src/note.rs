//! 存档：姿态、速度、朝向、操作杆、进水与时间戳写进空间的附加数据，方块由空间表自己存。
//!
//! 兼容旧版 `FORMAT = 1`（无时间戳、维度与操作杆，按缺省迁移），新写入使用 `FORMAT = 2`。
//! 严禁把物理库内部句柄、渲染句柄或进程指针写入存档。
use crate::catalog::Catalog;
use crate::fleet::{Fleet, State, RATE};
use crate::heading::Heading;
use crate::launch::bounds;
use mw_motion::{Pose, Quat};
use mw_save::{Reader, Writer};
use mw_space_store::{SpaceKey, Spaces};
use mw_vehicle::{Controls, Memory, Wheel};

/// 附加数据开头的标记，用来认出哪些空间是载具。
const MARK: &str = "vehicle";
/// 旧版载具附加数据格式（只读迁移）。
const FORMAT_V1: u8 = 1;
/// 当前载具附加数据格式。
pub const NOTE_VERSION: u8 = 2;
/// 写在扩展区开头的无核心下落体标记；普通载具和旧档都不带它。
const LOOSE_TAG: &[u8] = b"mw:loose\0";

/// 解码后的载具附加数据记录。
#[derive(Clone, Debug, PartialEq)]
pub struct VehicleNote {
    /// 原始格式版本（旧档迁移后仍保留来源版本供审计）。
    pub version: u8,
    /// 车头朝向。
    pub heading: Heading,
    /// 空间姿态（位置、朝向、线速度、角速度）。
    pub pose: Pose,
    /// 进水与控制状态记忆。
    pub memory: Memory,
    /// 保存时刻的游戏时间（整数毫秒；旧档为 `None`）。
    pub time_ms: Option<u64>,
    /// 所属维度稳定标识（空字符串或旧档为 `None`）。
    pub dim: Option<String>,
    /// 原样保留的未知扩展字节。
    pub extensions: Vec<u8>,
}

impl Fleet {
    /// 存档前调用：把每辆的状态写进自己的空间（附带当前时间与维度）。
    pub fn write_notes(&self, spaces: &mut Spaces) {
        let time_ms = self.done.unwrap_or(0) * 1000 / RATE;
        self.write_notes_at(spaces, time_ms, "");
    }

    /// 按显式游戏时刻与维度标识写入各载具的附加数据。
    pub fn write_notes_at(&self, spaces: &mut Spaces, time_ms: u64, dim: &str) {
        for (key, b) in &self.berths {
            let memory = match &b.state {
                State::Live(id) => self.physics.memory(*id).unwrap_or_default(),
                State::Frozen(_, m) => m.clone(),
                // 镜像归服务端存。
                State::Mirrored(..) => continue,
            };
            let mut existing_ext = spaces
                .get(*key)
                .and_then(|s| decode_note(s.note()).ok().flatten())
                .map(|n| n.extensions)
                .unwrap_or_default();
            if b.loose && !existing_ext.starts_with(LOOSE_TAG) {
                existing_ext.splice(0..0, LOOSE_TAG.iter().copied());
            } else if !b.loose && existing_ext.starts_with(LOOSE_TAG) {
                existing_ext.drain(..LOOSE_TAG.len());
            }
            let pose = self.pose_of(b);
            let mut w = Writer::new();
            w.str(MARK).u8(NOTE_VERSION).u8(b.heading.code());
            for v in pose.at.iter().chain(&pose.turn.0) {
                w.u64(v.to_bits());
            }
            for v in pose.velocity.iter().chain(&pose.spin) {
                w.u64(v.to_bits());
            }
            w.u64(time_ms).str(dim);
            let c = memory.controls;
            w.u32(c.throttle.to_bits())
                .u32(c.steer.to_bits())
                .u32(c.lift.to_bits())
                .u8(u8::from(c.brake))
                .u8(u8::from(c.manned));
            w.u32(memory.flood.len() as u32);
            for v in memory.flood {
                w.u32(v.to_bits());
            }
            w.u32(memory.wheels.len() as u32);
            for wh in &memory.wheels {
                for axis in wh.cell {
                    w.i32(axis);
                }
                w.u32(wh.droop.to_bits())
                    .u32(wh.steer.to_bits())
                    .u32(wh.roll.to_bits())
                    .u8(u8::from(wh.ground))
                    .u32(wh.slip.to_bits());
            }
            w.bytes(&existing_ext);
            if let Some(s) = spaces.get_mut(*key) {
                s.set_note(w.finish());
            }
        }
    }

    /// 读档后调用：认领空间表里的载具。它们先冻结着，周围加载齐了自己醒来。
    /// 返回读不懂的空间编号，那些原样留着不动。
    pub fn restore(&mut self, spaces: &Spaces, catalog: &Catalog) -> Vec<SpaceKey> {
        self.restore_in(spaces, catalog, "")
    }

    /// 同 [`Self::restore`]，若 `expected_dim` 非空且存档记录了维度，则拒绝跨维度同号附着。
    pub fn restore_in(
        &mut self,
        spaces: &Spaces,
        catalog: &Catalog,
        expected_dim: &str,
    ) -> Vec<SpaceKey> {
        let mut bad = Vec::new();
        for (key, space) in spaces.iter() {
            if space.wrap().is_some() {
                continue;
            }
            let decoded = match decode_note(space.note()) {
                Ok(Some(note)) => note,
                Ok(None) => continue,
                Err(_) => {
                    bad.push(key);
                    continue;
                }
            };
            if !expected_dim.is_empty() {
                if let Some(saved_dim) = &decoded.dim {
                    if saved_dim != expected_dim {
                        bad.push(key);
                        continue;
                    }
                }
            }
            let core = space
                .cells()
                .into_iter()
                .find_map(|(p, b)| catalog.is_core(b).then_some(p));
            if let Some(ms) = decoded.time_ms {
                let ticks = ms.saturating_mul(RATE) / 1000;
                self.done = Some(self.done.map_or(ticks, |d| d.min(ticks)));
            }
            let loose = decoded.extensions.starts_with(LOOSE_TAG);
            self.thaw_later(
                key,
                decoded.heading,
                core,
                loose,
                bounds(space),
                (decoded.pose, decoded.memory),
            );
        }
        bad
    }
}

/// 解码载具附加数据。若不是载具空间返回 `Ok(None)`；若损坏或版本未知返回 `Err`。
pub fn decode_note(bytes: &[u8]) -> Result<Option<VehicleNote>, String> {
    let mut r = Reader::new(bytes);
    if !r.str().is_ok_and(|m| m == MARK) {
        return Ok(None);
    }
    let version = r.u8()?;
    if version != FORMAT_V1 && version != NOTE_VERSION {
        return Err(format!("载具存档的格式版本 {version} 不认识"));
    }
    let heading = *Heading::ALL
        .get(usize::from(r.u8()?))
        .ok_or("载具朝向不对")?;
    let mut v = [0.0; 13];
    for slot in &mut v {
        *slot = f64::from_bits(r.u64()?);
        if !slot.is_finite() {
            return Err("载具姿态不是有限数".into());
        }
    }
    let [x, y, z, a, b, c, d, vx, vy, vz, sx, sy, sz] = v;
    let q_norm = a * a + b * b + c * c + d * d;
    if !q_norm.is_finite() || q_norm <= 1e-12 {
        return Err("载具朝向四元数非法".into());
    }
    let (time_ms, dim, controls) = if version == NOTE_VERSION {
        let t = r.u64()?;
        let dim_str = r.str()?.to_owned();
        let throttle = read_finite_f32(&mut r, "油门")?;
        let steer = read_finite_f32(&mut r, "转向")?;
        let lift = read_finite_f32(&mut r, "升降")?;
        let brake = read_flag(&mut r, "刹车")?;
        let manned = read_flag(&mut r, "在座")?;
        (
            Some(t),
            (!dim_str.is_empty()).then_some(dim_str),
            Controls {
                throttle: throttle.clamp(-1.0, 1.0),
                steer: steer.clamp(-1.0, 1.0),
                lift: lift.clamp(-1.0, 1.0),
                brake,
                manned,
            },
        )
    } else {
        (None, None, Controls::default())
    };
    let flood_len = r.u32()? as usize;
    if flood_len > bytes.len() / 4 {
        return Err("载具进水条目计数超限".into());
    }
    let mut memory = Memory {
        controls,
        wheels: Vec::new(),
        flood: Vec::with_capacity(flood_len),
    };
    for _ in 0..flood_len {
        let f = f32::from_bits(r.u32()?);
        if !f.is_finite() || !(0.0..=1.0).contains(&f) {
            return Err("载具进水值非法".into());
        }
        memory.flood.push(f);
    }
    if version == NOTE_VERSION {
        let wheel_len = r.u32()? as usize;
        if wheel_len > bytes.len() / 24 {
            return Err("载具车轮条目计数超限".into());
        }
        memory.wheels.reserve(wheel_len);
        for _ in 0..wheel_len {
            let cell = [r.i32()?, r.i32()?, r.i32()?];
            let droop = read_finite_f32(&mut r, "悬挂行程")?;
            let steer = read_finite_f32(&mut r, "车轮转向")?;
            let roll = read_finite_f32(&mut r, "车轮滚动")?;
            let ground = read_flag(&mut r, "车轮接地")?;
            let slip = read_finite_f32(&mut r, "车轮打滑")?;
            memory
                .wheels
                .push(Wheel::restored(cell, droop, steer, roll, ground, slip));
        }
    }
    let extensions = if version == NOTE_VERSION {
        r.bytes()?.to_vec()
    } else {
        Vec::new()
    };
    if !r.is_empty() {
        return Err("载具存档末尾有多余字节".into());
    }
    Ok(Some(VehicleNote {
        version,
        heading,
        pose: Pose {
            at: [x, y, z],
            turn: Quat([a, b, c, d]),
            velocity: [vx, vy, vz],
            spin: [sx, sy, sz],
        },
        memory,
        time_ms,
        dim,
        extensions,
    }))
}

fn read_finite_f32(r: &mut Reader<'_>, label: &str) -> Result<f32, String> {
    let v = f32::from_bits(r.u32()?);
    if !v.is_finite() {
        return Err(format!("载具{label}不是有限数"));
    }
    Ok(v)
}

fn read_flag(r: &mut Reader<'_>, label: &str) -> Result<bool, String> {
    match r.u8()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(format!("载具{label}标记非法")),
    }
}
