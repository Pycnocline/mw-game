//! 大型设备里会动的部分：机组的叶轮和堆芯的换料桥。它们不是方块，按设备的位置和朝向另摆造型。
//!
//! 数据来自 [`mw_world::spectacle`]，单机读本机工厂，联机随区块下发。

use super::{cranes, key, rotors};
use crate::game::VoxelGame;
use mw_scene::voxel::rig::{crowd::Stand, Look, Placed};
use mw_world::body::turned;
use mw_world::BlockPos;

/// 隔多久重读一次数据和光照（毫秒）。
const EVERY_MS: u64 = 200;

/// 一种造型摆在哪，都是朝北时相对控制器的偏移。
pub(super) struct Placement {
    /// 占的格子的两个角。
    pub low: [i32; 3],
    pub high: [i32; 3],
    /// 从哪两格取光：造型自己常被外壳围着，里面没有光。
    pub lit_from: [[i32; 3]; 2],
}

/// 控制器在 `at`、朝向 `turn` 的一台，动作走到第 `seconds` 秒。
pub(super) fn stand(
    at: BlockPos,
    turn: u8,
    place: &Placement,
    rig: u32,
    seconds: f32,
    light: [u8; 2],
) -> Stand {
    let (a, b) = (turned(place.low, turn), turned(place.high, turn));
    let low = at.offset(std::array::from_fn(|i| a[i].min(b[i])));
    Stand {
        id: key(at) ^ 1,
        rig,
        placed: Placed {
            at: [low.x, low.y, low.z].map(|v| v as f32),
            // 朝向顺时针数，造型的转角逆时针数。
            turns: (4 - turn % 4) % 4,
            look: Look::Run,
            seconds,
            clock: seconds,
            tilt: glam::Quat::IDENTITY,
            light,
        },
    }
}

/// 当前维度里看得到的这些部件。
#[derive(Default)]
pub(super) struct Moving {
    rotors: rotors::Rotors,
    cranes: cranes::Cranes,
    /// 上次走到的时刻，和下次重读的时刻。
    seen_ms: u64,
    due_ms: u64,
}

impl VoxelGame {
    /// 走到此刻，答此刻的样子。
    pub(super) fn spectacle_stands(&mut self, now_ms: u64) -> Vec<Stand> {
        let mut moving = std::mem::take(&mut self.dim.rigs.moving);
        // 换存档时钟会往回走，立刻重读。
        if now_ms >= moving.due_ms || now_ms < moving.seen_ms {
            moving.due_ms = now_ms + EVERY_MS;
            let seen = self.seen_spectacles();
            let light = |at: BlockPos, turn, place: &Placement| {
                let lit = place.lit_from.map(|d| {
                    let p = at.offset(turned(d, turn));
                    self.light_at(glam::IVec3::new(p.x, p.y, p.z))
                });
                lit.into_iter()
                    .flatten()
                    .fold([0; 2], |[b, s], l| [b.max(l.block * 17), s.max(l.sky * 17)])
            };
            moving.rotors.set(&seen, light);
            moving.cranes.set(&seen, light);
        }
        let dt = match moving.seen_ms {
            0 => 0.,
            seen => now_ms.saturating_sub(seen) as f32 / 1000.,
        };
        moving.seen_ms = now_ms;
        moving.rotors.run(dt);
        moving.cranes.run(dt);
        let rig = |name| self.models.rigs.find(name).map(|(at, _)| at);
        let mut out = Vec::new();
        if let Some(rig) = rig(rotors::RIG) {
            out.extend(moving.rotors.stands(rig));
        }
        if let Some(rig) = rig(cranes::RIG) {
            out.extend(moving.cranes.stands(rig));
        }
        self.dim.rigs.moving = moving;
        out
    }

    /// `radius` 格内最近一台在转的整机汽轮机组：机身上离 `at` 最近的一点，和转速 0..=1。
    pub fn turbine_near(&self, at: [f32; 3], radius: f32) -> Option<([f32; 3], f32)> {
        self.dim.rigs.moving.rotors.near(at, radius)
    }
}
