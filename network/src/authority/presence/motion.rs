//! 位移速度预算由模拟时间补充，重复请求和墙钟等待都不能额外获得位移。
use super::AuthorityState;
use crate::authority::block_table::WalkBoxes;
use crate::authority::{TerrainSnapshot, TERRAIN_ID};
use mw_world::{Aabb, BlockAccess, BlockId, BlockPos, Chunk, ChunkPos};
use std::collections::BTreeMap;

/// 创造身份的飞行上限，略高于客户端自适应飞行的硬上限（200）。
const CREATIVE_FLIGHT: f32 = 220.;
/// 一次连续碰撞检查的最长线段；更长的拆开查，避免扫过整个大长方体。
const SEGMENT: f32 = 8.;
/// 站立时的身体碰撞高度（格）。
pub(super) const STAND_HEIGHT: f32 = 1.7999;
/// 潜行时的身体碰撞高度（格）。
pub(super) const CROUCH_HEIGHT: f32 = 1.4999;

/// 分别限制水平、上升与下落速度。涵盖普通行走、疾跑、跳跃和飞行。
#[derive(Clone, Copy)]
pub(super) struct Budget {
    ms: u64,
    credit: [f32; 3],
    /// 上次换空间的时刻。
    switched: Option<u64>,
}

/// 上下结构时身体翻转、让开方块和两端时钟的误差，合起来最多差这么多格。
const SWITCH_SLACK: f32 = 3.5;
/// 这么久以内再换空间就不再放宽，免得来回换着多走路。
const SWITCH_REST_MS: u64 = 1000;

impl Budget {
    pub(super) fn new(ms: u64) -> Self {
        Self {
            ms,
            credit: [0.1; 3],
            switched: None,
        }
    }

    /// 额度算到了哪一刻。
    pub(super) fn spent_until(&self) -> u64 {
        self.ms
    }

    /// 传送以后重新计，保留换空间的时刻。
    pub(super) fn restart(&self, ms: u64) -> Self {
        Self {
            switched: self.switched,
            ..Self::new(ms)
        }
    }

    /// 换空间时的位移，`way` 是主世界里的位移。
    pub(super) fn switch(&self, ms: u64, way: [f32; 3], creative: bool) -> Option<Self> {
        let rested = self
            .switched
            .is_none_or(|t| ms.saturating_sub(t) >= SWITCH_REST_MS);
        let slack = if rested { SWITCH_SLACK } else { 0. };
        let length = way.iter().map(|v| v * v).sum::<f32>().sqrt();
        let keep = (length - slack).max(0.) / length.max(f32::EPSILON);
        let next = self.consume(ms, [0.; 3], way.map(|v| v * keep), creative)?;
        Some(Self {
            switched: Some(ms),
            ..next
        })
    }

    /// `creative` 取服务端记录的身份，不听客户端自报。
    pub(super) fn consume(
        &self,
        ms: u64,
        from: [f32; 3],
        to: [f32; 3],
        creative: bool,
    ) -> Option<Self> {
        self.consume_capped(ms, from, to, creative, 22.)
    }

    /// 同 [`Self::consume`]，允许按饥饿等限制收紧水平速度上限。
    pub(super) fn consume_capped(
        &self,
        ms: u64,
        from: [f32; 3],
        to: [f32; 3],
        creative: bool,
        horiz_cap: f32,
    ) -> Option<Self> {
        let elapsed = ms.saturating_sub(self.ms) as f32 * 0.001;
        let dy = to[1] - from[1];
        let limit = |normal: f32| if creative { CREATIVE_FLIGHT } else { normal };
        // `/speed` 开大时创造身份的水平上限一起放大。
        let across = if creative {
            CREATIVE_FLIGHT * (horiz_cap / 22.).max(1.)
        } else {
            horiz_cap
        };
        let costs = [
            (to[0] - from[0]).hypot(to[2] - from[2]) / across,
            dy.max(0.) / limit(16.),
            (-dy).max(0.) / limit(55.),
        ];
        let mut credit = self.credit;
        for (available, used) in credit.iter_mut().zip(costs) {
            *available = (*available + elapsed).min(0.35) - used;
            if *available < 0. {
                return None;
            }
        }
        Some(Self {
            ms,
            credit,
            ..*self
        })
    }
}

pub(in crate::authority) fn chunk(feet: [f32; 3]) -> ChunkPos {
    let [x, y, z] = feet.map(|x| x.floor() as i32);
    BlockPos::new(x, y, z).chunk()
}

pub(super) fn in_view(a: ChunkPos, b: ChunkPos) -> bool {
    a.x.abs_diff(b.x) <= 8 && a.y.abs_diff(b.y) <= 4 && a.z.abs_diff(b.z) <= 8
}

/// 只读地形区块视图：邻格只用于判断连接臂，未加载区块返回 `None`，不触发额外授权。
pub(in crate::authority) struct TerrainView<'a>(
    pub(in crate::authority) &'a BTreeMap<ChunkPos, Chunk>,
);

impl BlockAccess for TerrainView<'_> {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        self.0.get(&pos.chunk()).map(|c| c.get(pos.local()))
    }
}

/// 在主世界里移动是否可行，沿途区块须已载入并得到授权。
pub(in crate::authority) fn clear(
    st: &AuthorityState,
    ticket: &[u8; 32],
    from: [f32; 3],
    to: [f32; 3],
) -> bool {
    clear_with_height(st, ticket, from, to, STAND_HEIGHT)
}

/// 按指定体高检查主世界移动是否可行，沿途区块须已载入并得到授权。
pub(in crate::authority) fn clear_with_height(
    st: &AuthorityState,
    ticket: &[u8; 32],
    from: [f32; 3],
    to: [f32; 3],
    height: f32,
) -> bool {
    if !mw_world::pos_in_horizontal_f32(from) || !mw_world::pos_in_horizontal_f32(to) {
        return false;
    }
    let Some((_, terrain)) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID) else {
        return false;
    };
    let view = TerrainView(&terrain.chunks);
    let mut last_chunk = None;
    path_clear_with_height(
        &mut |p| {
            if last_chunk != Some(p.chunk()) {
                st.grants.authorize(ticket, p.chunk())?;
                last_chunk = Some(p.chunk());
            }
            terrain.chunks.get(&p.chunk())?;
            Some(st.block_table.walk_boxes(&view, p))
        },
        from,
        to,
        height,
    )
}

/// 沿 `from` 到 `to` 走过的格子里有什么：阻挡身体的盒子，`None` 表示这一格不许进。
pub(super) type Blocks<'f> = dyn FnMut(BlockPos) -> Option<WalkBoxes> + 'f;

/// 按指定体高检查给定方块中从 `from` 到 `to` 是否可行。
pub(super) fn path_clear_with_height(
    blocks: &mut Blocks<'_>,
    from: [f32; 3],
    to: [f32; 3],
    height: f32,
) -> bool {
    let longest = (0..3).fold(0f32, |m, i| m.max((to[i] - from[i]).abs()));
    let parts = (longest / SEGMENT).ceil().max(1.) as u32;
    let at = |k: u32| {
        if k == parts {
            to
        } else {
            std::array::from_fn(|i| from[i] + (to[i] - from[i]) * (k as f32 / parts as f32))
        }
    };
    (0..parts).all(|k| clear_step(blocks, at(k), at(k + 1), height))
}

/// 一段移动：直线通畅，或照身体的走法先竖直后水平、先水平后竖直通畅。直线会擦过台阶棱和墙角，
/// 直角路线的每一段都查过碰撞，放行它们不会让人穿墙。
fn clear_step(blocks: &mut Blocks<'_>, from: [f32; 3], to: [f32; 3], height: f32) -> bool {
    if straight(blocks, from, to, height) {
        return true;
    }
    let level = |y: f32| {
        [
            [from[0], y, from[2]],
            [to[0], y, from[2]],
            [from[0], y, to[2]],
            [to[0], y, to[2]],
        ]
    };
    let (low, high) = (level(from[1]), level(to[1]));
    let routes: [Vec<[f32; 3]>; 6] = [
        vec![high[0]],
        vec![low[3]],
        vec![high[0], high[1]],
        vec![high[0], high[2]],
        vec![low[1], low[3]],
        vec![low[2], low[3]],
    ];
    routes.into_iter().any(|corners| {
        let mut at = from;
        corners.iter().chain([&to]).all(|&next| {
            let open = straight(blocks, at, next, height);
            at = next;
            open
        })
    })
}

/// 沿移动线段做连续碰撞检查，防止低频上报时穿墙或跨越未授权区块。
/// 以脚底中心作为点，将每个障碍格按身体半径与身高向外扩展。
fn straight(blocks: &mut Blocks<'_>, from: [f32; 3], to: [f32; 3], height: f32) -> bool {
    let lo = [-0.2999, 0.0001, -0.2999];
    let hi = [0.2999, height, 0.2999];
    let span = |i: usize| {
        (from[i].min(to[i]) + lo[i]).floor() as i32..=(from[i].max(to[i]) + hi[i]).floor() as i32
    };
    for x in span(0) {
        for y in span(1) {
            for z in span(2) {
                let p = BlockPos::new(x, y, z);
                // 整格扫过的区间决定要不要授权与载入，实际阻挡按方块的碰撞盒判。
                if !sweeps(from, to, [x, y, z], Aabb::FULL, lo, hi) {
                    continue;
                }
                let Some(boxes) = blocks(p) else {
                    return false;
                };
                if boxes
                    .as_slice()
                    .iter()
                    .any(|&b| sweeps(from, to, [x, y, z], b, lo, hi))
                {
                    return false;
                }
            }
        }
    }
    true
}

/// 身体（相对脚底 `lo..hi`）沿线段移动时是否扫过 `cell` 格内的盒子 `b`。
fn sweeps(
    from: [f32; 3],
    to: [f32; 3],
    cell: [i32; 3],
    b: Aabb,
    lo: [f32; 3],
    hi: [f32; 3],
) -> bool {
    let mut enter = 0f32;
    let mut exit = 1f32;
    for i in 0..3 {
        let min = cell[i] as f32 + f32::from(b.min[i]) / 32.;
        let max = cell[i] as f32 + f32::from(b.max[i]) / 32.;
        let delta = to[i] - from[i];
        if delta == 0. {
            if from[i] + hi[i] <= min || from[i] + lo[i] >= max {
                return false;
            }
            continue;
        }
        let a = (min - hi[i] - from[i]) / delta;
        let c = (max - lo[i] - from[i]) / delta;
        enter = enter.max(a.min(c));
        exit = exit.min(a.max(c));
    }
    enter <= exit
}
