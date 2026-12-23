//! 领地图层：权威线程整份替换，网关线程按查询账户实时过滤。
//!
//! 只是权威领地域的一份只读副本，不落盘；重启后由权威线程从领地域重新发布。
//! 每个查询者只能看到本队领地与标记为公开的领地，其他队伍的非公开领地一律隐藏。

use std::collections::BTreeMap;
use std::sync::RwLock;

/// 一块领地在方块坐标下的矩形。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClaimArea {
    /// 最小方块 X 坐标。
    pub x: i32,
    /// 最小方块 Z 坐标。
    pub z: i32,
    /// X 方向宽度（方块）。
    pub w: i32,
    /// Z 方向高度（方块）。
    pub h: i32,
    /// 所属队伍名。
    pub name: String,
}

/// 领地图层的只读快照：玩家到队伍映射及每块领地的队伍与公开标记。
#[derive(Clone, Debug, Default)]
pub struct ClaimView {
    /// `(玩家账户编号 -> 队伍编号)`。
    pub teams: BTreeMap<u64, u32>,
    /// `(队伍编号, 是否公开, 方块坐标矩形)`。
    pub areas: Vec<(u32, bool, ClaimArea)>,
}

/// 权威线程写、网关线程读的领地副本。
#[derive(Default)]
pub struct ClaimStore(RwLock<ClaimView>);

impl ClaimStore {
    /// 整份替换领地视图。
    pub fn set(&self, view: ClaimView) {
        if let Ok(mut guard) = self.0.write() {
            *guard = view;
        }
    }

    /// 返回 `account` 可见的领地矩形：本队领地与公开领地。
    pub fn of(&self, account: u64) -> Vec<ClaimArea> {
        let Ok(view) = self.0.read() else {
            return Vec::new();
        };
        let mine = view.teams.get(&account).copied();
        view.areas
            .iter()
            .filter(|(team, public, _)| *public || mine == Some(*team))
            .map(|(_, _, area)| area.clone())
            .collect()
    }
}
