//! 可远行区域只保存规则，不把边界展开为常驻区块或启动时读盘列表。
use super::*;
use std::sync::{Arc, RwLock};

#[derive(Clone, Debug)]
pub(super) struct Rule {
    start: ChunkPos,
    end: ChunkPos,
    edit: bool,
    deny: bool,
}

/// 服务端开放给每名玩家的区块范围：水平与上下半径，单位区块。
#[derive(Clone, Copy, Debug)]
struct ViewRadius([u8; 2]);

impl Default for ViewRadius {
    fn default() -> Self {
        Self(DEFAULT_VIEW)
    }
}

/// 默认开放范围，盖得住客户端默认视距 12。
pub const DEFAULT_VIEW: [u8; 2] = [12, 6];
/// 开服者能设到的最大范围。
pub const MAX_VIEW: [u8; 2] = [24, 8];

#[derive(Clone, Debug, Default)]
pub(super) struct Regions {
    view: ViewRadius,
    rules: BTreeMap<PlayerId, Vec<Rule>>,
    centers: Arc<RwLock<BTreeMap<PlayerId, Window>>>,
}

// 只保存视距内每个轴坐标的进入代次。三轴最后进入的时间就是整个区块
// 连续可见的起点。跨界时重叠部分保留基线，往返和重连则必须重新拉取。
#[derive(Clone, Debug, Default)]
struct Window {
    center: Option<ChunkPos>,
    revision: u64,
    axes: [BTreeMap<i32, u64>; 3],
}
impl Window {
    fn update(&mut self, next: Option<ChunkPos>, [h, v]: [u8; 2]) {
        if self.center == next {
            return;
        }
        self.center = next;
        self.revision = self.revision.saturating_add(1);
        let Some(c) = next else {
            self.axes = Default::default();
            return;
        };
        for (axis, (at, radius)) in self
            .axes
            .iter_mut()
            .zip([(c.x, h), (c.y, v), (c.z, h)].map(|(at, r)| (at, i32::from(r))))
        {
            axis.retain(|&key, _| key.abs_diff(at) <= radius as u32);
            for key in at - radius..=at + radius {
                axis.entry(key).or_insert(self.revision);
            }
        }
    }
    fn epoch(&self, p: ChunkPos) -> Option<u64> {
        Some(
            *self.axes[0]
                .get(&p.x)?
                .max(self.axes[1].get(&p.y)?)
                .max(self.axes[2].get(&p.z)?),
        )
    }
}

impl Rule {
    /// 整个世界可读可改，账号进服时用。
    pub(super) fn everywhere() -> Self {
        let n = bound();
        Self {
            start: ChunkPos::new(-n, -n, -n),
            end: ChunkPos::new(n, n, n),
            edit: true,
            deny: false,
        }
    }
}

/// 实体协议使用有符号毫米坐标。留出生成器采样邻域及完整区块的余量。
fn bound() -> i32 {
    i32::MAX / (1000 * mw_world::CHUNK_SIZE) - 2
}

impl Regions {
    pub(super) fn of(&self, player: PlayerId) -> Option<&[Rule]> {
        self.rules.get(&player).map(Vec::as_slice)
    }

    pub(super) fn offset(&self, player: PlayerId, p: ChunkPos, exact: bool) -> Option<u64> {
        if exact {
            return Some(0);
        }
        self.centers.read().ok()?.get(&player)?.epoch(p)
    }

    pub(super) fn add(&mut self, fields: &[&str]) -> Result<()> {
        let &[id, action, x0, y0, z0, x1, y1, z1] = fields else {
            bail!("invalid region rule")
        };
        let player = PlayerId(id.parse()?);
        let start = ChunkPos::new(x0.parse()?, y0.parse()?, z0.parse()?);
        let end = ChunkPos::new(x1.parse()?, y1.parse()?, z1.parse()?);
        ensure!(
            player.0 != 0 && matches!(action, "read" | "edit" | "deny"),
            "invalid region permission"
        );
        let limit = bound();
        for (a, b) in [(start.x, end.x), (start.y, end.y), (start.z, end.z)] {
            ensure!(a >= -limit && b <= limit && a <= b, "invalid region bounds");
        }
        let rules = self.rules.entry(player).or_default();
        ensure!(rules.len() < 256, "too many region rules");
        rules.push(Rule {
            start,
            end,
            edit: action == "edit",
            deny: action == "deny",
        });
        Ok(())
    }

    pub(super) fn validate(&self, players: &BTreeMap<PlayerId, TicketDigest>) -> Result<()> {
        ensure!(
            self.rules.keys().all(|id| players.contains_key(id)),
            "region without a spawn grant"
        );
        Ok(())
    }
}

impl AuthorityGrants {
    pub(super) fn permits(&self, player: PlayerId, p: ChunkPos, edit: bool) -> bool {
        let exact = self.exact(player, p);
        self.ruled(player, p, edit)
            && (exact
                || self.rules_of(player).is_none()
                || self.regions.offset(player, p, false).is_some())
    }

    /// 只看规则，不看玩家此刻的视距。
    pub(super) fn ruled(&self, player: PlayerId, p: ChunkPos, edit: bool) -> bool {
        let exact = self.exact(player, p);
        let Some(rules) = self.rules_of(player) else {
            return exact;
        };
        let mut allow = exact;
        for r in rules {
            if (r.start.x..=r.end.x).contains(&p.x)
                && (r.start.y..=r.end.y).contains(&p.y)
                && (r.start.z..=r.end.z).contains(&p.z)
            {
                if r.deny {
                    return false;
                }
                allow |= !edit || r.edit;
            }
        }
        allow
    }

    /// 设开放范围（水平、上下半径，区块），超出 [`MAX_VIEW`] 的按上限算。开服前设。
    pub fn set_view_radius(&mut self, [h, v]: [u8; 2]) {
        self.regions.view = ViewRadius([h.clamp(1, MAX_VIEW[0]), v.clamp(1, MAX_VIEW[1])]);
    }

    /// 当前开放范围。进服回复会告诉客户端，客户端只要范围内的区块。
    pub fn view_radius(&self) -> [u8; 2] {
        self.regions.view.0
    }

    /// 记住的位置按规则可达时，先把视距中心挪过去，落点核对才看得到那里。
    pub(in crate::authority) fn approach(&self, player: PlayerId, feet: [f32; 3]) -> bool {
        let chunk = feet.map(|f| (f.floor() as i32).div_euclid(mw_world::CHUNK_SIZE));
        let [x, y, z] = chunk;
        if self.rules_of(player).is_some() && self.ruled(player, ChunkPos::new(x, y, z), false) {
            self.track_position(player, feet);
            return true;
        }
        false
    }

    /// 主机接受移动或出生后更新视距中心。客户端不能自行指定授权中心。
    pub fn track_position(&self, player: PlayerId, feet: [f32; 3]) {
        if self.rules_of(player).is_none() {
            return;
        }
        if !feet.iter().all(|f| f.is_finite()) {
            return self.clear_position(player);
        }
        let [x, y, z] = feet.map(|f| (f.floor() as i32).div_euclid(mw_world::CHUNK_SIZE));
        if let Ok(mut map) = self.regions.centers.write() {
            map.entry(player)
                .or_default()
                .update(Some(ChunkPos::new(x, y, z)), self.regions.view.0);
        }
    }
    /// 离场或租约失效后移除区域视距。
    pub fn clear_position(&self, player: PlayerId) {
        if let Ok(mut map) = self.regions.centers.write() {
            if let Some(w) = map.get_mut(&player) {
                w.update(None, self.regions.view.0);
            }
        }
    }
    pub(in crate::authority) fn in_use(&self, pos: ChunkPos) -> bool {
        let members = self.open.iter().flat_map(|o| o.directory.members());
        (self.regions.rules.keys().copied())
            .chain(members.map(PlayerId))
            .any(|id| self.permits(id, pos, false))
    }

    /// 所有当前激活区域视距窗口的中心区块坐标。
    pub(in crate::authority) fn active_centers(&self) -> Vec<ChunkPos> {
        self.regions
            .centers
            .read()
            .map(|map| map.values().filter_map(|w| w.center).collect())
            .unwrap_or_default()
    }

    /// 是否属于精确授权块（含出生区块），常驻淘汰兜底路径不得移除此类区块。
    pub(in crate::authority) fn is_exact_grant(&self, pos: ChunkPos) -> bool {
        self.visible.iter().any(|&(_, p)| p == pos)
            || self.open.as_ref().is_some_and(|o| o.spawn.contains(&pos))
    }
    pub(in crate::authority) fn can_edit(
        &self,
        ticket: &TicketDigest,
        p: ChunkPos,
    ) -> Option<(PlayerId, u64)> {
        let pair = self.authorize(ticket, p)?;
        self.permits(pair.0, p, true).then_some(pair)
    }
    /// 按玩家号判编辑权，不要票据：服务端内部事件（伤害、死亡）没有票据可用。与 [`Self::can_edit`] 同一规则。
    pub(in crate::authority) fn can_edit_player(&self, player: PlayerId, p: ChunkPos) -> bool {
        self.allowed(player, p) && self.permits(player, p, true)
    }
    /// 玩家按授权规则有没有这个区块的编辑权，不看此刻在哪、在不在线：
    /// 点完炸药走开以后，炸到哪里仍按点火人的权限算。
    pub(in crate::authority) fn owns(&self, player: PlayerId, p: ChunkPos) -> bool {
        self.policy.check_allowed(player).is_ok() && self.ruled(player, p, true)
    }
    /// 登记过的玩家是不是人人都有这个区块的编辑权，离线的也算，进不来的（封禁等）不算。
    /// 一个玩家都没有时答否。
    pub(in crate::authority) fn everyone_owns(&self, p: ChunkPos) -> bool {
        let members = self.open.iter().flat_map(|o| o.directory.members());
        let mut players =
            (self.tickets.values().map(|&(player, _)| player)).chain(members.map(PlayerId));
        let mut allowed = players
            .by_ref()
            .filter(|&player| self.policy.check_allowed(player).is_ok())
            .peekable();
        allowed.peek().is_some() && allowed.all(|player| self.owns(player, p))
    }
    pub(in crate::authority) fn regional(&self) -> bool {
        !self.regions.rules.is_empty() || self.open.is_some()
    }
}

#[test]
fn region_round_trip_renews_only_expired_subscriptions() {
    let mut g = AuthorityGrants::new();
    g.set_view_radius([8, 4]);
    let id = PlayerId(1);
    let p = ChunkPos::new(0, 0, 0);
    g.regions
        .add(&["1", "read", "-32", "-4", "-8", "32", "4", "8"])
        .unwrap();
    let go = |x| g.track_position(id, [(x * mw_world::CHUNK_SIZE) as f32, 0., 0.]);
    go(0);
    let first = g.subscription(id, p).unwrap();
    go(8);
    assert_eq!(g.subscription(id, p), Some(first));
    go(9);
    assert_eq!(g.subscription(id, p), None);
    go(0);
    let returned = g.subscription(id, p).unwrap();
    assert!(returned > first);
    g.set_visible(id, p, false).unwrap();
    go(10);
    go(0);
    assert_eq!(g.subscription(id, p), None);
    let restored = g.set_visible(id, p, true).unwrap();
    assert_eq!(g.subscription(id, p), Some(restored));
    assert!(restored > returned);
    g.clear_position(id);
    assert_eq!(g.subscription(id, p), None);
    go(0);
    assert!(g.subscription(id, p).unwrap() > restored);
}
