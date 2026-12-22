//! 站在会动的结构上时的位置核对。
//!
//! 客户端报格子坐标，主世界坐标由服务端按结构此刻的姿态算出，所以结构带着人走不占速度预算。
//! 在同一个结构里走动，按格子里的真实位移限速、按格子里的方块查碰撞。上下结构时两端都换成
//! 主世界坐标比较，眼睛经过的路线不能穿过方块，落点要容得下身体。
use super::motion::{chunk, path_clear, Budget};
use super::way::{boxes, cell, Around, Point};
use super::{clear, AuthorityState, Entry};
use crate::authority::decks::Deck;
use crate::authority::{Aboard, PlayerPose};
use mw_session::PlayerId;
use mw_space::Hold;
use mw_world::BlockPos;

/// 眼睛离脚底多高。换空间时眼睛的位置不变，所以拿它比较两端。
const EYE: f64 = 1.62;
/// 身体中段离脚底多高。和眼睛一起用来查人是否穿进别的坐标系里的方块。
const WAIST: f64 = 0.9;
/// 结构留人的范围之外再放宽多少，格。
const HOLD_SLACK: f64 = 1.0;
/// 往下找立足处找多深，格。比一次跳跃高一点。
const BELOW: i32 = 2;

impl AuthorityState {
    /// 玩家此刻的位姿。站在结构上的人跟着结构走，主世界坐标要按现在的姿态重算。
    pub(super) fn pose_now(&self, id: PlayerId, entry: &Entry) -> PlayerPose {
        let mut pose = entry.pose;
        // 编号只在所在维度里有意义；换进来的不是那个维度时用上次算好的位置。
        if let Some(a) = pose
            .aboard
            .filter(|_| self.dims.current(id).dim == self.cur_dim)
        {
            if let Some(deck) = self.decks.at(a.space, self.world.now_ms()) {
                pose.feet = narrow(deck.placed.point_out(wide(a.feet)));
            }
        }
        pose
    }

    /// 玩家站在哪个附着空间的哪里，在主世界时为空。
    pub(in crate::authority) fn aboard(&self, id: PlayerId) -> Option<Aboard> {
        let entry = self.presence.0.get(&id).filter(|e| self.live(id, e))?;
        entry.pose.aboard
    }

    /// 站在这个附着空间上的人，坐标是空间自己的。
    pub(in crate::authority) fn riders(&self, space: u32) -> Vec<(PlayerId, [f32; 3])> {
        let all = self.presence.0.keys();
        all.filter_map(|&id| Some((id, self.aboard(id).filter(|a| a.space == space)?.feet)))
            .collect()
    }
}

/// 核对一次至少有一端在结构上的移动，返回采纳的位姿和剩余预算。
pub(super) fn step(
    st: &AuthorityState,
    ticket: &[u8; 32],
    (pose, budget): (&PlayerPose, &Budget),
    proposed: PlayerPose,
    (ms, creative): (u64, bool),
) -> Option<(PlayerPose, Budget)> {
    // 结构没了的人按最后的主世界位置算。
    let from = pose
        .aboard
        .and_then(|a| Some((a, st.decks.at(a.space, ms)?)));
    let to = match proposed.aboard {
        None => None,
        Some(mut a) => {
            let deck = st.decks.at(a.space, ms)?;
            a.feet = narrow(deck.placed.grid.unwind(wide(a.feet)));
            held(st, &deck, &a).then_some(())?;
            Some((a, deck))
        }
    };
    let feet = match &to {
        Some((a, deck)) => narrow(deck.placed.point_out(wide(a.feet))),
        None => proposed.feet,
    };
    st.grants.authorize(ticket, chunk(feet))?;
    let seated = |a: &Aboard| {
        let (player, _) = st.grants.authorize_any(ticket)?;
        st.decks.seated(player, a.space, a.feet).then_some(())
    };
    let budget = match (&from, &to) {
        // 坐上驾驶位已经由命令核对过；座位顶上再矮也坐得下。
        (_, Some((a, _))) if seated(a).is_some() => budget.restart(ms),
        (Some((a, deck)), Some((b, _))) if a.space == b.space => {
            walk(st, ticket, deck, (a, b), budget, (ms, creative))?
        }
        _ => {
            let eye = height(&from, pose.feet, EYE);
            let [new_eye, new_waist] = [EYE, WAIST].map(|up| height(&to, proposed.feet, up));
            let way = std::array::from_fn(|i| (new_eye[i] - eye[i]) as f32);
            let budget = budget.switch(ms, way, creative)?;
            let fits = match &to {
                Some((a, deck)) => path_clear(&mut |p| Some(boxes(st, deck, p)), a.feet, a.feet),
                None => clear(st, ticket, feet, feet),
            };
            let around = Around::new(st, ticket, ms);
            // 身体翻了过来，眼睛没碰到东西不代表腰没有。
            let open = around.arrives(eye, new_eye) && around.arrives(new_eye, new_waist);
            (fits && open).then_some(budget)?
        }
    };
    let pose = PlayerPose {
        feet,
        aboard: to.map(|(a, _)| a),
        ..proposed
    };
    Some((pose, budget))
}

/// 在同一个结构里走动。
fn walk(
    st: &AuthorityState,
    ticket: &[u8; 32],
    deck: &Deck<'_>,
    (a, b): (&Aboard, &Aboard),
    budget: &Budget,
    (ms, creative): (u64, bool),
) -> Option<Budget> {
    let grid = &deck.placed.grid;
    let start = wide(a.feet);
    let end = grid.near(wide(b.feet), start);
    // 弯曲的格子各处疏密不同，取两端里较长的真实长度。
    let paces = [start, end].map(|p| grid.pace(p, [1.0; 3]));
    let way = std::array::from_fn(|i| ((end[i] - start[i]) / paces[0][i].min(paces[1][i])) as f32);
    let budget = budget.consume(ms, [0.; 3], way, creative)?;
    // 从座位下到旁边的甲板要绕过椅子，不走直线，只查落点。
    let down =
        st.decks.beside_seat(a.space, a.feet, 0.1) && st.decks.beside_seat(a.space, b.feet, 1.2);
    let first = if down { narrow(end) } else { a.feet };
    let clear = path_clear(&mut |p| Some(boxes(st, deck, p)), first, narrow(end));
    // 结构旁边的主世界方块也挡人，不能借着结构的坐标穿过去。
    let around = Around::new(st, ticket, ms);
    let open = [EYE, WAIST].into_iter().all(|up| {
        let [p, q] = [a, b].map(|a| {
            let [x, y, z] = wide(a.feet);
            deck.placed.point_out([x, y + up, z])
        });
        around.passes(p, q, Some(a.space))
    });
    (clear && open).then_some(budget)
}

/// 主世界里走动时，附着空间的方块也挡人。沿途的主世界方块另由 [`clear`] 细查。
pub(super) fn beside(
    st: &AuthorityState,
    ticket: &[u8; 32],
    from: [f32; 3],
    to: [f32; 3],
    ms: u64,
) -> bool {
    let around = Around::new(st, ticket, ms);
    around.decks.is_empty()
        || [EYE, WAIST].into_iter().all(|up| {
            let [p, q] = [from, to].map(|feet| height(&None, feet, up));
            around.passes(p, q, None)
        })
}

/// 是否还在结构的留人范围里。站在高楼上的人离地面再远也还在，所以脚下不远有方块也算。
fn held(st: &AuthorityState, deck: &Deck<'_>, a: &Aboard) -> bool {
    match deck.hold {
        Hold::Field { leave, .. } => {
            f64::from(a.feet[1]) <= leave + HOLD_SLACK || stands(st, deck, wide(a.feet))
        }
        // 载具没有自己的重力，脚下有甲板才算在上面。
        Hold::Touch { .. } => stands(st, deck, wide(a.feet)),
        // 炉子的环只能看，不能站上去。
        Hold::Never => false,
    }
}

/// 脚下几格之内有方块可踩，跳起来和站在方块边上的都算。
fn stands(st: &AuthorityState, deck: &Deck<'_>, feet: Point) -> bool {
    let at = cell(feet);
    (-1..=1).any(|x| {
        (-1..=1).any(|z| {
            (-BELOW..=0).any(|y| {
                let p = BlockPos::new(at.x + x, at.y + y, at.z + z);
                !boxes(st, deck, p).is_empty()
            })
        })
    })
}

/// 脚底往上 `up` 格处在主世界的位置。
fn height(at: &Option<(Aboard, Deck<'_>)>, feet: [f32; 3], up: f64) -> Point {
    let raise = |[x, y, z]: Point| [x, y + up, z];
    match at {
        Some((a, deck)) => deck.placed.point_out(raise(wide(a.feet))),
        None => raise(wide(feet)),
    }
}

fn wide(p: [f32; 3]) -> Point {
    p.map(f64::from)
}

fn narrow(p: Point) -> [f32; 3] {
    p.map(|v| v as f32)
}

impl AuthorityState {
    /// 乘载具的人走了，载具跟着走。
    pub(super) fn drag_vehicle(&mut self, id: PlayerId, feet: [f32; 3]) {
        let under = [feet[0], feet[1] - mw_transport::BOAT_SEAT_UP, feet[2]];
        let wet = crate::authority::exec_vehicle::afloat(self, under);
        let railed = crate::authority::exec_vehicle::on_rail(self, under);
        self.wildlife.follow_rider(id.0, feet, |_| wet, |_| railed);
    }
}
