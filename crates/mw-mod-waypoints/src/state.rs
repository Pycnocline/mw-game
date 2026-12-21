//! 路标域的宿主无关状态：命令执行、查询与存档入口。单机与服务端共用这一份。
//!
//! 命令是空白分隔的文本，可在最前面加 `@维度`（不含空白，至多 [`DIM_MAX`] 个字）指明作用的维度，
//! 缺省为 [`DEFAULT_DIM`]。同名覆盖、名称重复、死亡点保留个数都按维度分开算。
//! - `add x y z 名称…`：新增，同维度同名（不分大小写）则覆盖，返回新编号的小端四字节。
//! - `remove 编号`、`remove_name 名称…`：删除。
//! - `beam|team|enable 编号 0|1`：光柱、队伍可见、启用。`color 编号 0..7`、`icon 编号 n`。
//! - `select 编号`：选作指南针目标（0 取消）。
//! - `death x y z`：记死亡点，每维度只留最近 [`DEATH_KEEP`] 个；`clear_deaths` 清掉并返回个数。
//! - `home x y z`、`home_clear`：个人家的回退存储（个人家归领地域时不用）。

use crate::{store, BOOK_MAX, DEATH_KEEP, DEATH_PREFIX, DEFAULT_DIM, DIM_MAX, HOME_MAX, NAME_MAX};
use mw_items::tools_map_waypoints::{Pos, WaypointBook};
use mw_items::tools_map_waypoints_later::WpColor;
use std::collections::BTreeMap;

/// 路标除光柱与队伍标记之外的属性（来自管理器规则的并集）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Meta {
    /// 所在维度。
    pub dim: String,
    /// 是否启用（停用的不在地图与屏幕上显示）。
    pub enabled: bool,
    /// 颜色。
    pub color: WpColor,
    /// 图标编号。
    pub icon: u16,
    /// 是否死亡点。
    pub death: bool,
}

impl Meta {
    pub(crate) fn new(dim: &str, death: bool) -> Self {
        Meta {
            dim: dim.to_owned(),
            enabled: true,
            color: WpColor::White,
            icon: 0,
            death,
        }
    }
}

/// 全部玩家的状态，也是域快照。
#[derive(Clone, Debug, Default)]
pub struct WaypointsSnapshot {
    /// 各玩家的路标簿。
    pub books: BTreeMap<u64, WaypointBook>,
    /// 各玩家选作指南针目标的路标编号。
    pub selected: BTreeMap<u64, u32>,
    /// 各玩家各路标的属性，键与 `books` 里的编号一一对应。
    pub meta: BTreeMap<u64, BTreeMap<u32, Meta>>,
    /// 各玩家各维度的家（回退存储）。
    pub homes: BTreeMap<(u64, String), Pos>,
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
    let name: String = words
        .join(" ")
        .chars()
        .filter(|c| !c.is_control())
        .take(NAME_MAX)
        .collect();
    let name = name.trim().to_string();
    (!name.is_empty()).then_some(name)
}

pub(crate) fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

impl WaypointsSnapshot {
    /// 从存档字节读出；`None` 是空域。
    pub fn open(bytes: Option<&[u8]>) -> Result<Self, String> {
        bytes.map_or_else(|| Ok(Self::default()), store::load)
    }

    /// 写成存档字节。
    pub fn save(&self) -> Vec<u8> {
        store::save(self)
    }

    fn count(&self, player: u64) -> usize {
        self.books.get(&player).map_or(0, |b| b.all().len())
    }

    fn insert(&mut self, player: u64, name: &str, at: Pos, meta: Meta) -> u32 {
        let id = self.books.entry(player).or_default().add(name, at);
        self.meta.entry(player).or_default().insert(id, meta);
        id
    }

    fn drop_wp(&mut self, player: u64, id: u32) -> bool {
        let Some(book) = self.books.get_mut(&player) else {
            return false;
        };
        if !book.remove(id) {
            return false;
        }
        if let Some(m) = self.meta.get_mut(&player) {
            m.remove(&id);
        }
        if self.selected.get(&player) == Some(&id) {
            self.selected.remove(&player);
        }
        true
    }

    fn edit(&mut self, player: u64, id: u32, f: impl FnOnce(&mut Meta)) -> Result<Vec<u8>, String> {
        let m = self
            .meta
            .get_mut(&player)
            .and_then(|m| m.get_mut(&id))
            .ok_or("没有这个路标")?;
        f(m);
        Ok(Vec::new())
    }

    /// 以 `player` 的身份执行一条命令，返回命令的输出字节。
    pub fn apply(&mut self, player: u64, text: &str) -> Result<Vec<u8>, String> {
        let mut args: Vec<&str> = text.split_ascii_whitespace().collect();
        let mut dim = DEFAULT_DIM.to_owned();
        if let Some(d) = args.first().and_then(|a| a.strip_prefix('@')) {
            if d.is_empty() || d.chars().count() > DIM_MAX {
                return Err("维度标识无效".into());
            }
            dim = d.to_owned();
            args.remove(0);
        }
        match args.as_slice() {
            ["add", x, y, z, name @ ..] => {
                let at = (num(x)?, num(y)?, num(z)?);
                let name = clean(name).ok_or("路标名称不能为空")?;
                let old = self.find(player, &dim, &name).map(|e| e.wp.id);
                if old.is_none() && self.count(player) >= BOOK_MAX {
                    return Err("路标已满".into());
                }
                if let Some(id) = old {
                    self.drop_wp(player, id);
                }
                let id = self.insert(player, &name, at, Meta::new(&dim, false));
                Ok(id.to_le_bytes().to_vec())
            }
            ["remove", id] => self.remove(player, num(id)?),
            ["remove_name", name @ ..] => {
                let name = clean(name).ok_or("路标名称不能为空")?;
                let id = self.find(player, &dim, &name).ok_or("没有这个路标")?.wp.id;
                self.remove(player, id)
            }
            [op @ ("beam" | "team"), id, on] => {
                let (id, on) = (num(id)?, flag(on)?);
                self.edit(player, id, |_| {})?;
                let book = self.books.get_mut(&player).ok_or("没有这个路标")?;
                if *op == "beam" {
                    book.set_beam(id, on);
                } else {
                    book.set_team(id, on);
                }
                Ok(Vec::new())
            }
            ["enable", id, on] => {
                let on = flag(on)?;
                self.edit(player, num(id)?, |m| m.enabled = on)
            }
            ["color", id, c] => {
                let color = WpColor::from_index(num(c)?).ok_or("颜色编号只能是 0 到 7")?;
                self.edit(player, num(id)?, |m| m.color = color)
            }
            ["icon", id, n] => {
                let icon = num(n)?;
                self.edit(player, num(id)?, |m| m.icon = icon)
            }
            ["select", id] => {
                let id: u32 = num(id)?;
                if id == 0 {
                    self.selected.remove(&player);
                } else {
                    self.edit(player, id, |_| {})?;
                    self.selected.insert(player, id);
                }
                Ok(Vec::new())
            }
            ["death", x, y, z] => self.death(player, &dim, (num(x)?, num(y)?, num(z)?)),
            ["clear_deaths"] => {
                let ids = self.death_ids(player, &dim);
                for (_, id) in &ids {
                    self.drop_wp(player, *id);
                }
                Ok((ids.len() as u32).to_le_bytes().to_vec())
            }
            ["home", x, y, z] => {
                let key = (player, dim);
                let known = self.homes.contains_key(&key);
                let mine = self.homes.keys().filter(|k| k.0 == player).count();
                if !known && mine >= HOME_MAX {
                    return Err("家已满".into());
                }
                self.homes.insert(key, (num(x)?, num(y)?, num(z)?));
                Ok(Vec::new())
            }
            ["home_clear"] => {
                self.homes.remove(&(player, dim));
                Ok(Vec::new())
            }
            _ => Err("路标指令无效".into()),
        }
    }

    fn remove(&mut self, player: u64, id: u32) -> Result<Vec<u8>, String> {
        if self.drop_wp(player, id) {
            Ok(Vec::new())
        } else {
            Err("没有这个路标".into())
        }
    }

    /// 某维度的死亡点（序号, 编号），序号升序。
    fn death_ids(&self, player: u64, dim: &str) -> Vec<(u32, u32)> {
        let mut marks: Vec<(u32, u32)> = self
            .entries(player, dim)
            .into_iter()
            .filter(|e| e.meta.death)
            .filter_map(|e| {
                let n = e.wp.name.strip_prefix(DEATH_PREFIX)?.trim().parse().ok()?;
                Some((n, e.wp.id))
            })
            .collect();
        marks.sort();
        marks
    }

    fn death(&mut self, player: u64, dim: &str, at: Pos) -> Result<Vec<u8>, String> {
        let mut marks = self.death_ids(player, dim);
        let next = marks.last().map_or(1, |m| m.0 + 1);
        while marks.len() >= DEATH_KEEP {
            let (_, id) = marks.remove(0);
            self.drop_wp(player, id);
        }
        if self.count(player) >= BOOK_MAX {
            return Err("路标已满".into());
        }
        let name = format!("{DEATH_PREFIX} {next}");
        let id = self.insert(player, &name, at, Meta::new(dim, true));
        Ok(id.to_le_bytes().to_vec())
    }
}
