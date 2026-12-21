//! 路标域的只读查询：按玩家与维度列路标、按名查找、取家、列队友可见的路标。

use crate::state::{same, Meta, WaypointsSnapshot};
use mw_items::tools_map_waypoints::{Pos, Waypoint};

/// 一条路标与它的属性。
#[derive(Clone, Copy, Debug)]
pub struct Entry<'a> {
    /// 路标本体。
    pub wp: &'a Waypoint,
    /// 属性。
    pub meta: &'a Meta,
}

impl WaypointsSnapshot {
    /// 玩家在某维度的全部路标，按编号升序。
    pub fn entries(&self, player: u64, dim: &str) -> Vec<Entry<'_>> {
        let (Some(book), Some(metas)) = (self.books.get(&player), self.meta.get(&player)) else {
            return Vec::new();
        };
        book.all()
            .iter()
            .filter_map(|wp| {
                Some(Entry {
                    wp,
                    meta: metas.get(&wp.id)?,
                })
            })
            .filter(|e| e.meta.dim == dim)
            .collect()
    }

    /// 按名称（不分大小写）在某维度找路标。
    pub fn find(&self, player: u64, dim: &str, name: &str) -> Option<Entry<'_>> {
        self.entries(player, dim)
            .into_iter()
            .find(|e| same(&e.wp.name, name))
    }

    /// 某维度的家（回退存储）。
    pub fn home(&self, player: u64, dim: &str) -> Option<Pos> {
        self.homes.get(&(player, dim.to_owned())).copied()
    }

    /// 队友（`mates`，含不含自己由调用方定）在某维度开了队伍可见且启用的路标，按玩家与编号升序。
    pub fn team_entries(&self, mates: &[u64], dim: &str) -> Vec<(u64, Entry<'_>)> {
        let mut out = Vec::new();
        for &m in mates {
            for e in self.entries(m, dim) {
                if e.wp.team && e.meta.enabled {
                    out.push((m, e));
                }
            }
        }
        out.sort_by_key(|(m, e)| (*m, e.wp.id));
        out
    }
}
