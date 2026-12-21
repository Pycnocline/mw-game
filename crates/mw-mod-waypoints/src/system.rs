//! 路标系统：命令、快照与持久化入口。

use mw_items::tools_map_waypoints::{Waypoint, WaypointBook};
use mw_runtime::{Context, System, Wake};
use std::collections::BTreeMap;

/// 路标域的命令、快照与持久化标识。
pub const WAYPOINTS_ID: &str = "base:waypoints";
/// 名称的最大字数。
pub const NAME_MAX: usize = 24;
/// 每个玩家的路标条数上限（待平衡）。
pub const BOOK_MAX: usize = 64;

/// 全部玩家的只读副本。
#[derive(Clone, Debug, Default)]
pub struct WaypointsSnapshot {
    /// 各玩家的路标簿。
    pub books: BTreeMap<u64, WaypointBook>,
    /// 各玩家选作指南针目标的路标编号。
    pub selected: BTreeMap<u64, u32>,
}

#[derive(Default)]
pub(crate) struct Waypoints {
    pub(crate) state: WaypointsSnapshot,
}

fn num<T: std::str::FromStr>(s: &str) -> Result<T, String> {
    s.parse().map_err(|_| "数字无效".to_string())
}

fn flag(s: &str) -> Result<bool, String> {
    match s {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err("开关只能是 0 或 1".into()),
    }
}

/// 名称清理：去掉控制字符、首尾空白，截到 [`NAME_MAX`] 字；空名返回 `None`。
fn clean(words: &[&str]) -> Option<String> {
    let joined = words.join(" ");
    let name: String = joined
        .chars()
        .filter(|c| !c.is_control())
        .take(NAME_MAX)
        .collect();
    let name = name.trim().to_string();
    (!name.is_empty()).then_some(name)
}

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

impl Waypoints {
    fn find(&self, player: u64, name: &str) -> Option<&Waypoint> {
        self.state
            .books
            .get(&player)?
            .all()
            .iter()
            .find(|w| same(&w.name, name))
    }
}

impl System for Waypoints {
    type Snapshot = WaypointsSnapshot;
    fn name(&self) -> &'static str {
        WAYPOINTS_ID
    }
    fn writes(&self) -> &[&'static str] {
        &[WAYPOINTS_ID]
    }
    fn first_wake(&self) -> Wake {
        Wake::Idle
    }
    fn tick(&mut self, _: &mut Context<'_>) -> Wake {
        Wake::Idle
    }

    fn command_as(&mut self, player: u64, _now: u64, bytes: &[u8]) -> Result<Vec<u8>, String> {
        let text = std::str::from_utf8(bytes).map_err(|_| "命令编码无效")?;
        let args: Vec<_> = text.split_ascii_whitespace().collect();
        match args.as_slice() {
            ["add", x, y, z, name @ ..] => {
                let at = (num(x)?, num(y)?, num(z)?);
                let name = clean(name).ok_or("路标名称不能为空")?;
                let old = self.find(player, &name).map(|w| w.id);
                let book = self.state.books.entry(player).or_default();
                if old.is_none() && book.all().len() >= BOOK_MAX {
                    return Err("路标已满".into());
                }
                if let Some(id) = old {
                    book.remove(id);
                    if self.state.selected.get(&player) == Some(&id) {
                        self.state.selected.remove(&player);
                    }
                }
                Ok(book.add(&name, at).to_le_bytes().to_vec())
            }
            ["remove", id] => self.remove(player, num(id)?),
            ["remove_name", name @ ..] => {
                let name = clean(name).ok_or("路标名称不能为空")?;
                let id = self.find(player, &name).ok_or("没有这个路标")?.id;
                self.remove(player, id)
            }
            [op @ ("beam" | "team"), id, on] => {
                let (id, on) = (num(id)?, flag(on)?);
                let book = self.state.books.get_mut(&player).ok_or("没有这个路标")?;
                book.get(id).ok_or("没有这个路标")?;
                if *op == "beam" {
                    book.set_beam(id, on);
                } else {
                    book.set_team(id, on);
                }
                Ok(Vec::new())
            }
            ["select", id] => {
                let id: u32 = num(id)?;
                if id == 0 {
                    self.state.selected.remove(&player);
                } else {
                    let book = self.state.books.get(&player).ok_or("没有这个路标")?;
                    book.get(id).ok_or("没有这个路标")?;
                    self.state.selected.insert(player, id);
                }
                Ok(Vec::new())
            }
            _ => Err("路标指令无效".into()),
        }
    }

    fn snapshot(&self) -> WaypointsSnapshot {
        self.state.clone()
    }

    fn save(&self) -> Vec<u8> {
        crate::store::save(&self.state)
    }

    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != self.version() {
            return Err("路标域版本无效".into());
        }
        Ok(Self {
            state: crate::store::load(bytes)?,
        })
    }
}

impl Waypoints {
    fn remove(&mut self, player: u64, id: u32) -> Result<Vec<u8>, String> {
        let book = self.state.books.get_mut(&player).ok_or("没有这个路标")?;
        if !book.remove(id) {
            return Err("没有这个路标".into());
        }
        if self.state.selected.get(&player) == Some(&id) {
            self.state.selected.remove(&player);
        }
        Ok(Vec::new())
    }
}
