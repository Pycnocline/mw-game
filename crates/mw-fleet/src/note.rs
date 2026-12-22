//! 存档：姿态、朝向和进水写进空间的附加数据，方块由空间表自己存。
use crate::catalog::Catalog;
use crate::fleet::{Fleet, State};
use crate::heading::Heading;
use crate::launch::bounds;
use mw_motion::{Pose, Quat};
use mw_save::{Reader, Writer};
use mw_space_store::{SpaceKey, Spaces};
use mw_vehicle::Memory;

/// 附加数据开头的标记，用来认出哪些空间是载具。
const MARK: &str = "vehicle";
const FORMAT: u8 = 1;

impl Fleet {
    /// 存档前调用：把每辆的状态写进自己的空间。
    pub fn write_notes(&self, spaces: &mut Spaces) {
        for (key, b) in &self.berths {
            let flood = match &b.state {
                State::Live(id) => self.physics.memory(*id).unwrap_or_default().flood,
                State::Frozen(_, m) => m.flood.clone(),
                // 镜像归服务端存。
                State::Mirrored(..) => continue,
            };
            let pose = self.pose_of(b);
            let mut w = Writer::new();
            w.str(MARK).u8(FORMAT).u8(b.heading.code());
            for v in pose.at.iter().chain(&pose.turn.0) {
                w.u64(v.to_bits());
            }
            for v in pose.velocity.iter().chain(&pose.spin) {
                w.u64(v.to_bits());
            }
            w.u32(flood.len() as u32);
            for v in flood {
                w.u32(v.to_bits());
            }
            if let Some(s) = spaces.get_mut(*key) {
                s.set_note(w.finish());
            }
        }
    }

    /// 读档后调用：认领空间表里的载具。它们先冻结着，周围加载齐了自己醒来。
    /// 返回读不懂的空间编号，那些原样留着不动。
    pub fn restore(&mut self, spaces: &Spaces, catalog: &Catalog) -> Vec<SpaceKey> {
        let mut bad = Vec::new();
        for (key, space) in spaces.iter() {
            let mut r = Reader::new(space.note());
            if space.wrap().is_some() || !r.str().is_ok_and(|m| m == MARK) {
                continue;
            }
            let Ok((heading, pose, memory)) = decode(&mut r) else {
                bad.push(key);
                continue;
            };
            let core = space
                .cells()
                .into_iter()
                .find_map(|(p, b)| catalog.is_core(b).then_some(p));
            self.thaw_later(key, heading, core, bounds(space), (pose, memory));
        }
        bad
    }
}

fn decode(r: &mut Reader<'_>) -> Result<(Heading, Pose, Memory), String> {
    if r.u8()? != FORMAT {
        return Err("载具存档的格式不认识".into());
    }
    let heading = *Heading::ALL
        .get(usize::from(r.u8()?))
        .ok_or("载具朝向不对")?;
    let mut v = [0.0; 13];
    for v in &mut v {
        *v = f64::from_bits(r.u64()?);
        if !v.is_finite() {
            return Err("载具姿态不是正常的数".into());
        }
    }
    let [x, y, z, a, b, c, d, vx, vy, vz, sx, sy, sz] = v;
    let mut memory = Memory::default();
    for _ in 0..r.u32()? {
        memory.flood.push(f32::from_bits(r.u32()?));
    }
    let pose = Pose {
        at: [x, y, z],
        turn: Quat([a, b, c, d]),
        velocity: [vx, vy, vz],
        spin: [sx, sy, sz],
    };
    Ok((heading, pose, memory))
}
