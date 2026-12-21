//! 位移速度预算由模拟时间补充，重复请求和墙钟等待都不能额外获得位移。
use super::AuthorityState;
use crate::authority::{TerrainSnapshot, TERRAIN_ID};
use mw_world::{BlockPos, ChunkPos};

/// 分别限制水平、上升与下落速度。涵盖普通行走、疾跑、跳跃和飞行。
#[derive(Clone, Copy)]
pub(super) struct Budget {
    ms: u64,
    credit: [f32; 3],
}

impl Budget {
    pub(super) fn new(ms: u64) -> Self {
        Self {
            ms,
            credit: [0.1; 3],
        }
    }

    pub(super) fn consume(&self, ms: u64, from: [f32; 3], to: [f32; 3]) -> Option<Self> {
        let elapsed = ms.saturating_sub(self.ms) as f32 * 0.001;
        let dy = to[1] - from[1];
        let costs = [
            (to[0] - from[0]).hypot(to[2] - from[2]) / 22.,
            dy.max(0.) / 16.,
            (-dy).max(0.) / 55.,
        ];
        let mut credit = self.credit;
        for (available, used) in credit.iter_mut().zip(costs) {
            *available = (*available + elapsed).min(0.35) - used;
            if *available < 0. {
                return None;
            }
        }
        Some(Self { ms, credit })
    }
}

pub(super) fn chunk(feet: [f32; 3]) -> ChunkPos {
    let [x, y, z] = feet.map(|x| x.floor() as i32);
    BlockPos::new(x, y, z).chunk()
}

pub(super) fn in_view(a: ChunkPos, b: ChunkPos) -> bool {
    a.x.abs_diff(b.x) <= 8 && a.y.abs_diff(b.y) <= 4 && a.z.abs_diff(b.z) <= 8
}

/// 沿移动线段做连续碰撞检查，防止低频上报时穿墙或跨越未授权区块。
/// 以脚底中心作为点，将每个障碍格按身体半径与身高向外扩展。
pub(in crate::authority) fn clear(
    st: &AuthorityState,
    ticket: &[u8; 32],
    from: [f32; 3],
    to: [f32; 3],
) -> bool {
    let Some((_, terrain)) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID) else {
        return false;
    };
    let lo = [-0.2999, 0.0001, -0.2999];
    let hi = [0.2999, 1.7999, 0.2999];
    let span = |i: usize| {
        (from[i].min(to[i]) + lo[i]).floor() as i32..=(from[i].max(to[i]) + hi[i]).floor() as i32
    };
    let mut last_chunk = None;
    for x in span(0) {
        for y in span(1) {
            for z in span(2) {
                let p = BlockPos::new(x, y, z);
                let mut enter = 0f32;
                let mut exit = 1f32;
                for (i, coord) in [x, y, z].into_iter().enumerate() {
                    let delta = to[i] - from[i];
                    if delta == 0. {
                        continue;
                    }
                    let a = (coord as f32 - hi[i] - from[i]) / delta;
                    let b = (coord as f32 + 1. - lo[i] - from[i]) / delta;
                    enter = enter.max(a.min(b));
                    exit = exit.min(a.max(b));
                }
                if enter > exit {
                    continue;
                }
                if last_chunk != Some(p.chunk()) {
                    if st.grants.authorize(ticket, p.chunk()).is_none() {
                        return false;
                    }
                    last_chunk = Some(p.chunk());
                }
                if terrain
                    .chunks
                    .get(&p.chunk())
                    .is_none_or(|c| !st.block_table.passable(c.get(p.local())))
                {
                    return false;
                }
            }
        }
    }
    true
}
