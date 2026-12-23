//! 单机的个人视图：一名玩家、一个当前维度，按名字读写路标，改动经路标域命令生效。
//!
//! 桌面叠加界面按“当前维度的名字列表”画地图、传送和聊天命令，用这一层就不必自己拼命令文本。
//! 状态仍是 [`WaypointsSnapshot`]，存档字节与服务端同一格式；改动后 [`PlayerView::take_save`]
//! 交出新字节，由宿主写进存档域。个人家的主维度可以由领地域外部给出（见 [`PlayerView::set_main_home`]）。

use crate::WaypointsSnapshot;
use mw_runtime::Coord;

/// 一个路标：名字与方块坐标。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Point {
    /// 名称。
    pub name: String,
    /// 方块坐标。
    pub pos: [Coord; 3],
}

/// 一名玩家在当前维度的路标视图。
#[derive(Clone, Debug)]
pub struct PlayerView {
    snap: WaypointsSnapshot,
    player: u64,
    main: String,
    dim: String,
    external_home: bool,
    main_home: Option<[Coord; 3]>,
    dirty: bool,
    /// 当前维度的家。
    pub home: Option<[Coord; 3]>,
}

fn norm(name: &str) -> String {
    name.split_ascii_whitespace().collect::<Vec<_>>().join(" ")
}

fn arr(p: (Coord, Coord, Coord)) -> [Coord; 3] {
    [p.0, p.1, p.2]
}

impl PlayerView {
    /// 新视图，当前在主维度 `main`。`external_home` 为真时主维度的家归外部（领地域），本域不存。
    pub fn new(player: u64, main: &str, external_home: bool) -> Self {
        PlayerView {
            snap: WaypointsSnapshot::default(),
            player,
            main: main.to_owned(),
            dim: main.to_owned(),
            external_home,
            main_home: None,
            dirty: false,
            home: None,
        }
    }

    fn refresh_home(&mut self) {
        self.home = if self.external_home && self.dim == self.main {
            self.main_home
        } else {
            self.snap.home(self.player, &self.dim).map(arr)
        };
    }

    /// 从存档字节换入全部状态；读不出时保持原状并返回原因。
    pub fn load(&mut self, bytes: Option<&[u8]>) -> Result<(), String> {
        self.snap = WaypointsSnapshot::open(bytes)?;
        self.dirty = false;
        self.refresh_home();
        Ok(())
    }

    /// 有未写出的改动时交出存档字节并清除标记；没有则为 `None`。
    pub fn take_save(&mut self) -> Option<Vec<u8>> {
        std::mem::take(&mut self.dirty).then(|| self.snap.save())
    }

    /// 写出失败后把改动重新标成未写出，下次再试。
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// 当前维度标识。
    pub fn dim(&self) -> &str {
        &self.dim
    }

    /// 切到另一个维度；已在该维度什么都不做。
    pub fn enter(&mut self, dim: &str) {
        if dim != self.dim {
            self.dim = dim.to_owned();
            self.refresh_home();
        }
    }

    /// 领地域给出的主维度的家（只在 `external_home` 时有意义）。
    pub fn set_main_home(&mut self, home: Option<[Coord; 3]>) {
        self.main_home = home;
        self.refresh_home();
    }

    fn run(&mut self, text: &str) -> Result<Vec<u8>, String> {
        let out = self
            .snap
            .apply(self.player, &format!("@{} {text}", self.dim))?;
        self.dirty = true;
        Ok(out)
    }

    /// 当前维度已启用的路标，按编号升序。
    pub fn list(&self) -> Vec<Point> {
        self.snap
            .entries(self.player, &self.dim)
            .iter()
            .filter(|e| e.meta.enabled)
            .map(|e| Point {
                name: e.wp.name.clone(),
                pos: arr(e.wp.pos),
            })
            .collect()
    }

    /// 按名字（不分大小写）找当前维度的路标。
    pub fn find(&self, name: &str) -> Option<Point> {
        let e = self.snap.find(self.player, &self.dim, &norm(name))?;
        Some(Point {
            name: e.wp.name.clone(),
            pos: arr(e.wp.pos),
        })
    }

    /// 新增或覆盖同名路标。
    pub fn add(&mut self, name: &str, at: [Coord; 3]) -> Result<(), String> {
        let [x, y, z] = at;
        self.run(&format!("add {x} {y} {z} {}", norm(name)))
            .map(drop)
    }

    /// 按名字删除当前维度的路标，返回是否删到。
    pub fn remove(&mut self, name: &str) -> bool {
        self.run(&format!("remove_name {}", norm(name))).is_ok()
    }

    /// 记当前维度的家。主维度的家归外部时只改内存里的视图，由调用方交给领地域。
    pub fn set_home(&mut self, at: [Coord; 3]) -> Result<(), String> {
        if self.external_home && self.dim == self.main {
            self.main_home = Some(at);
        } else {
            let [x, y, z] = at;
            self.run(&format!("home {x} {y} {z}"))?;
        }
        self.refresh_home();
        Ok(())
    }

    /// 在当前维度记一个死亡点（只保留最近几个）。
    pub fn record_death(&mut self, at: [Coord; 3]) -> Result<(), String> {
        let [x, y, z] = at;
        self.run(&format!("death {x} {y} {z}")).map(drop)
    }

    /// 底层状态，只读。
    pub fn snapshot(&self) -> &WaypointsSnapshot {
        &self.snap
    }
}
