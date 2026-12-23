//! 暂存差量：对玩家状态的绝对写入（“槽 3 := X”），可编码。

use crate::rec::{read_opt, write_opt, StackRec};
use crate::{Mode, Pose, Respawn};
use mw_items::PlayerProgress;
use mw_runtime::action::Stage as StageTrait;
use mw_runtime::{Reader, Writer};
use std::collections::BTreeMap;

/// 差量条目数上限，防止损坏数据撑爆内存。
const MAX_ENTRIES: usize = 8192;

/// 格位地址：模式码、区域码、格序号。
pub(crate) type SlotAddr = (u8, u8, u16);

/// 对单个玩家的写入集合。每一项都是写入后的最终值。
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PlayerWrite {
    pub(crate) mode: Option<Mode>,
    pub(crate) pose: Option<Pose>,
    /// 外层为是否写入，内层为写入的值（`None` 表示清除重生点）。
    pub(crate) respawn: Option<Option<Respawn>>,
    pub(crate) slots: BTreeMap<SlotAddr, Option<StackRec>>,
    pub(crate) selected: BTreeMap<u8, u8>,
    pub(crate) cursor: BTreeMap<u8, Option<StackRec>>,
    /// 每个模式写入后的锁定格表（升序、无重复）。
    pub(crate) locked: BTreeMap<u8, Vec<u16>>,
    /// 写入后的玩家历练与铭刻种子状态。
    pub(crate) progress: Option<PlayerProgress>,
}

impl PlayerWrite {
    pub(crate) fn is_empty(&self) -> bool {
        self.mode.is_none()
            && self.pose.is_none()
            && self.respawn.is_none()
            && self.slots.is_empty()
            && self.selected.is_empty()
            && self.cursor.is_empty()
            && self.locked.is_empty()
            && self.progress.is_none()
    }
}

/// 玩家域的暂存差量，按玩家号分组。绝对写入，重复应用结果相同。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlayerStage {
    pub(crate) players: BTreeMap<u64, PlayerWrite>,
}

impl PlayerStage {
    /// 被写入的玩家号，升序。
    pub fn players(&self) -> impl Iterator<Item = u64> + '_ {
        self.players.keys().copied()
    }
}

fn w_f64s(w: &mut Writer, v: &[f64; 3]) {
    for x in v {
        w.u64(x.to_bits());
    }
}

fn r_f64s(r: &mut Reader<'_>) -> Result<[f64; 3], String> {
    Ok([
        f64::from_bits(r.u64()?),
        f64::from_bits(r.u64()?),
        f64::from_bits(r.u64()?),
    ])
}

pub(crate) fn write_pose(w: &mut Writer, p: &Pose) {
    w_f64s(w, &p.pos);
    w.u32(p.yaw.to_bits()).u32(p.pitch.to_bits());
}

pub(crate) fn read_pose(r: &mut Reader<'_>) -> Result<Pose, String> {
    let pose = Pose {
        pos: r_f64s(r)?,
        yaw: f32::from_bits(r.u32()?),
        pitch: f32::from_bits(r.u32()?),
    };
    if !pose.is_valid() {
        return Err("位姿无效".into());
    }
    Ok(pose)
}

pub(crate) fn write_respawn(w: &mut Writer, rp: &Respawn) {
    w_f64s(w, &rp.pos);
    match rp.bed {
        None => {
            w.u8(0);
        }
        Some(b) => {
            w.u8(1).i32(b[0]).i32(b[1]).i32(b[2]);
        }
    }
}

pub(crate) fn read_respawn(r: &mut Reader<'_>) -> Result<Respawn, String> {
    let pos = r_f64s(r)?;
    if pos.iter().any(|v| !v.is_finite()) {
        return Err("重生点无效".into());
    }
    let bed = match r.u8()? {
        0 => None,
        1 => Some([r.i32()?, r.i32()?, r.i32()?]),
        _ => return Err("床标记无效".into()),
    };
    Ok(Respawn { pos, bed })
}

impl PlayerWrite {
    fn encode(&self, w: &mut Writer) {
        w.u8(self.mode.map_or(0xff, Mode::code));
        match &self.pose {
            None => {
                w.u8(0);
            }
            Some(p) => {
                w.u8(1);
                write_pose(w, p);
            }
        }
        match &self.respawn {
            None => {
                w.u8(0);
            }
            Some(None) => {
                w.u8(1);
            }
            Some(Some(rp)) => {
                w.u8(2);
                write_respawn(w, rp);
            }
        }
        w.u32(self.slots.len() as u32);
        for (&(m, a, i), rec) in &self.slots {
            w.u8(m).u8(a).u32(u32::from(i));
            write_opt(w, rec.as_ref());
        }
        w.u32(self.selected.len() as u32);
        for (&m, &s) in &self.selected {
            w.u8(m).u8(s);
        }
        w.u32(self.cursor.len() as u32);
        for (&m, rec) in &self.cursor {
            w.u8(m);
            write_opt(w, rec.as_ref());
        }
        w.u32(self.locked.len() as u32);
        for (&m, list) in &self.locked {
            w.u8(m).u32(list.len() as u32);
            for &i in list {
                w.u32(u32::from(i));
            }
        }
        match self.progress {
            None => {
                w.u8(0);
            }
            Some(p) => {
                w.u8(1).u64(p.xp).u64(p.total_xp_earned).u64(p.ench_nonce);
            }
        }
    }

    fn decode(r: &mut Reader<'_>) -> Result<Self, String> {
        let mode = match r.u8()? {
            0xff => None,
            c => Some(Mode::from_code(c).ok_or("模式码无效")?),
        };
        let pose = match r.u8()? {
            0 => None,
            1 => Some(read_pose(r)?),
            _ => return Err("位姿标记无效".into()),
        };
        let respawn = match r.u8()? {
            0 => None,
            1 => Some(None),
            2 => Some(Some(read_respawn(r)?)),
            _ => return Err("重生点标记无效".into()),
        };
        let mut out = PlayerWrite {
            mode,
            pose,
            respawn,
            ..Default::default()
        };
        for _ in 0..bounded(r.u32()?)? {
            let (m, a) = (r.u8()?, r.u8()?);
            let i = u16::try_from(r.u32()?).map_err(|_| "格序号越界")?;
            if Mode::from_code(m).is_none() || a >= crate::diff::AREAS {
                return Err("格位地址无效".into());
            }
            out.slots.insert((m, a, i), read_opt(r)?);
        }
        for _ in 0..bounded(r.u32()?)? {
            let (m, s) = (r.u8()?, r.u8()?);
            if Mode::from_code(m).is_none() {
                return Err("模式码无效".into());
            }
            out.selected.insert(m, s);
        }
        for _ in 0..bounded(r.u32()?)? {
            let m = r.u8()?;
            if Mode::from_code(m).is_none() {
                return Err("模式码无效".into());
            }
            out.cursor.insert(m, read_opt(r)?);
        }
        for _ in 0..bounded(r.u32()?)? {
            let m = r.u8()?;
            if Mode::from_code(m).is_none() {
                return Err("模式码无效".into());
            }
            let mut list = Vec::new();
            for _ in 0..bounded(r.u32()?)? {
                list.push(u16::try_from(r.u32()?).map_err(|_| "锁定格序号越界")?);
            }
            if list.windows(2).any(|w| w[0] >= w[1]) {
                return Err("锁定格表须升序且不重复".into());
            }
            out.locked.insert(m, list);
        }
        out.progress = match r.u8()? {
            0 => None,
            1 => Some(PlayerProgress {
                xp: r.u64()?,
                total_xp_earned: r.u64()?,
                ench_nonce: r.u64()?,
            }),
            _ => return Err("进度标记无效".into()),
        };
        Ok(out)
    }
}

fn bounded(n: u32) -> Result<usize, String> {
    let n = n as usize;
    if n > MAX_ENTRIES {
        return Err("差量条目过多".into());
    }
    Ok(n)
}

impl StageTrait for PlayerStage {
    fn is_empty(&self) -> bool {
        self.players.values().all(PlayerWrite::is_empty)
    }

    fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        let live: Vec<_> = self.players.iter().filter(|(_, v)| !v.is_empty()).collect();
        w.u32(live.len() as u32);
        for (id, write) in live {
            w.u64(*id);
            write.encode(&mut w);
        }
        w.finish()
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        let mut players = BTreeMap::new();
        for _ in 0..bounded(r.u32()?)? {
            let id = r.u64()?;
            if players.insert(id, PlayerWrite::decode(&mut r)?).is_some() {
                return Err("差量中玩家重复".into());
            }
        }
        if !r.is_empty() {
            return Err("差量存在多余字节".into());
        }
        Ok(Self { players })
    }
}
