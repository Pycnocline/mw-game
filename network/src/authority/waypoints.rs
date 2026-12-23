//! 服务端路标宿主：规则与存档全在共享的 `mw_mod_waypoints::WaypointsSnapshot`（与单机同一份），这里只接线。
//!
//! - 状态：[`WaypointsServer`] 独占 `waypoints_state` 域，与单机同名同字节，随存档批次写出。
//! - 命令：`/waypoint` 由服务端裁决，位置取服务端权威位置，维度取玩家当前维度，不信客户端报的坐标。
//! - 死亡：玩家死亡时服务端自己记一个死亡点（每维度保留最近几个，见路标域）。
//! - 队伍：`/waypoint shared` 列队友开了队伍可见的路标。服务端目前没有装队伍域，
//!   [`mates_of`] 只返回玩家自己，装了领地域以后改这一处。
//! - 与单机不同：命令不写交接日志，改动在下一次存档批次落盘；崩溃会丢上一批次之后的路标改动。

use super::srv_cmd::{ServerCommandOutcome, ServerCommandReceipt};
use super::state::AuthorityState;
use crate::web::Mark;
use anyhow::{anyhow, Context, Result};
use mw_mod_waypoints::{WaypointsSnapshot, DEFAULT_DIM, STATE_DOMAIN};
use mw_runtime::{PackPlan, StateStore};
use mw_session::PlayerId;
use std::collections::BTreeMap;

/// 清单里的路标包标识，对应 `mw_mod_waypoints::MANIFEST`。
const WAYPOINTS_PACK: &str = mw_mod_waypoints::MANIFEST.id;
/// 回执消息的字节上限（回执编码上限是 512）。
const MESSAGE_MAX: usize = 480;

/// 路标宿主与它独占的状态。
pub(in crate::authority) struct WaypointsServer {
    state: WaypointsSnapshot,
    rev: u64,
}

/// 装配路标宿主。计划里没有路标包时不接线，`waypoints_state` 域原样保留。
/// 存档读不出时拒绝开服，与其他玩法包一致。
pub(in crate::authority) fn open(
    plan: &PackPlan,
    store: &mut dyn StateStore,
) -> Result<Option<WaypointsServer>> {
    if !plan.contains(WAYPOINTS_PACK) {
        return Ok(None);
    }
    let bytes = store.read_state(STATE_DOMAIN)?;
    let state =
        WaypointsSnapshot::open(bytes.as_deref()).map_err(|e| anyhow!("{STATE_DOMAIN}: {e}"))?;
    Ok(Some(WaypointsServer { state, rev: 0 }))
}

/// 玩家的队友（含自己），升序。暂时没有队伍域，只有自己。
fn mates_of(player: u64) -> Vec<u64> {
    vec![player]
}

fn fit(lines: Vec<String>) -> String {
    let mut out = String::new();
    for (i, line) in lines.iter().enumerate() {
        if out.len() + line.len() + 2 > MESSAGE_MAX {
            out.push_str(&format!("\n... +{}", lines.len() - i));
            break;
        }
        if i > 0 {
            out.push('\n');
        }
        out.push_str(line);
    }
    out
}

impl WaypointsServer {
    /// 写 `waypoints_state` 域，字节与单机相同。
    pub(in crate::authority) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        store.write_state(STATE_DOMAIN, &self.state.save())?;
        Ok(())
    }

    /// 每次改动加一。
    pub(in crate::authority) fn revision(&self) -> u64 {
        self.rev
    }

    /// 各玩家在主世界启用中的路标，给网页地图用。
    pub(in crate::authority) fn web_marks(&self) -> BTreeMap<u64, Vec<Mark>> {
        let of = |player: &u64| {
            let rows = self.state.entries(*player, DEFAULT_DIM);
            let marks = rows.iter().filter(|e| e.meta.enabled);
            let marks = marks.map(|e| (e.wp.name.clone(), e.wp.pos.0, e.wp.pos.2));
            (*player, marks.collect())
        };
        self.state.books.keys().map(of).collect()
    }

    /// 玩家死亡：在服务端权威位置记一个死亡点。路标已满或位置越界等失败不影响死亡本身。
    pub(in crate::authority) fn record_death(&mut self, player: u64, dim: &str, at: [f32; 3]) {
        let Some([x, y, z]) = floor_pos(at) else {
            return;
        };
        if self
            .state
            .apply(player, &format!("@{dim} death {x} {y} {z}"))
            .is_ok()
        {
            self.rev += 1;
        }
    }

    pub(in crate::authority) fn set_home(
        &mut self,
        player: u64,
        dim: &str,
        [x, y, z]: [i32; 3],
    ) -> Result<()> {
        let line = format!("@{dim} home {x} {y} {z}");
        self.state.apply(player, &line).map_err(|e| anyhow!(e))?;
        self.rev += 1;
        Ok(())
    }

    pub(in crate::authority) fn home(&self, player: u64, dim: &str) -> Option<[i32; 3]> {
        self.state.home(player, dim).map(|p| [p.0, p.1, p.2])
    }

    /// 按名字找自己的路标。
    pub(in crate::authority) fn named(
        &self,
        player: u64,
        dim: &str,
        name: &str,
    ) -> Option<[i32; 3]> {
        let p = self.state.find(player, dim, name)?.wp.pos;
        Some([p.0, p.1, p.2])
    }

    /// 档案柜标出的矿床记成本人的路标；同名的已经记过就不重复记，路标已满不影响读档案。
    pub(in crate::authority) fn record_ore(
        &mut self,
        player: u64,
        dim: &str,
        name: &str,
        [x, y, z]: [i64; 3],
    ) {
        let known = self
            .state
            .entries(player, dim)
            .iter()
            .any(|e| e.wp.name == name);
        let line = format!("@{dim} add {x} {y} {z} {name}");
        if !known && self.state.apply(player, &line).is_ok() {
            self.rev += 1;
        }
    }

    /// 执行一条 `/waypoint` 子命令，返回回执消息与是否改了状态。
    fn run(
        &mut self,
        (player, dim, at): (u64, &str, Option<[f32; 3]>),
        line: &str,
    ) -> Result<(String, bool)> {
        let args: Vec<&str> = line.split_ascii_whitespace().collect();
        let pass = |s: &mut Self, text: String| -> Result<(String, bool)> {
            s.state.apply(player, &text).map_err(|e| anyhow!(e))?;
            Ok(("ok".to_owned(), true))
        };
        match args.as_slice() {
            ["add", name @ ..] => {
                let raw = at.context("position unknown")?;
                let [x, y, z] = floor_pos(raw).context("waypoint coordinates out of range")?;
                let out = self
                    .state
                    .apply(
                        player,
                        &format!("@{dim} add {x} {y} {z} {}", name.join(" ")),
                    )
                    .map_err(|e| anyhow!(e))?;
                let id = u32::from_le_bytes(out.try_into().map_err(|_| anyhow!("bad id"))?);
                Ok((format!("waypoint #{id} at {x} {y} {z}"), true))
            }
            ["remove", name @ ..] => pass(self, format!("@{dim} remove_name {}", name.join(" "))),
            ["list"] => {
                let rows = self.state.entries(player, dim);
                let lines = rows
                    .iter()
                    .map(|e| row(e.wp.id, e.wp, e.meta.enabled))
                    .collect();
                Ok((fit(lines), false))
            }
            ["shared"] => {
                let rows = self.state.team_entries(&mates_of(player), dim);
                let lines = rows
                    .iter()
                    .map(|(p, e)| format!("player {p} {}", row(e.wp.id, e.wp, e.meta.enabled)))
                    .collect();
                Ok((fit(lines), false))
            }
            [op, rest @ ..] => pass(self, format!("@{dim} {op} {}", rest.join(" "))),
            [] => Err(anyhow!("empty waypoint command")),
        }
    }
}

fn floor_pos(at: [f32; 3]) -> Option<[i32; 3]> {
    let x = mw_world::floor_to_coord(f64::from(at[0]))?;
    let y = mw_world::floor_to_coord(f64::from(at[1]))?;
    let z = mw_world::floor_to_coord(f64::from(at[2]))?;
    mw_world::in_horizontal_bounds(i64::from(x), i64::from(z)).then_some([x, y, z])
}

fn row(id: u32, wp: &mw_items::tools_map_waypoints::Waypoint, enabled: bool) -> String {
    let (x, y, z) = wp.pos;
    let mut s = format!("#{id} {} {x} {y} {z}", wp.name);
    for (on, tag) in [(wp.beam, " beam"), (wp.team, " team"), (!enabled, " off")] {
        if on {
            s.push_str(tag);
        }
    }
    s
}

/// `/waypoint`：只改发令玩家自己的路标。
pub(super) fn run(
    st: &mut AuthorityState,
    player: PlayerId,
    line: &str,
) -> Result<ServerCommandReceipt> {
    let at = st.player_position(player);
    let dim = st.dims.current(player).dim.as_str().to_owned();
    let w = st.waypoints.as_mut().context("waypoints are not enabled")?;
    let (message, changed) = w.run((player.0, &dim, at), line)?;
    w.rev += u64::from(changed);
    Ok(ServerCommandReceipt {
        outcome: ServerCommandOutcome::Applied,
        revision: w.rev,
        chunk: None,
        message,
    })
}

#[cfg(test)]
mod tests;
