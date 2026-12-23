//! 四域只读视图的合集，并回答修订、现有量与容量。

use crate::base::keys::res_key;
use crate::Lookup;
use mw_items::ItemStack;
use mw_mod_containers::{ContainersRead, CONTAINERS_ID};
use mw_mod_drops::{DropsRead, DROPS_ID};
use mw_mod_player::{PlayerRead, PLAYER_ID};
use mw_mod_terrain::{TerrainRead, TERRAIN_ID};
use mw_runtime::action::{Place, PlaceGate, ResKey, Scope, ScopeKey};

/// 四个域的只读视图。权威位姿与手持取自玩家域，不收客户端数据。
///
/// 各域 `Domain::View` 是不带生命周期的 `dyn` 类型（默认 `'static`），
/// 因此视图的具体类型自身必须是 `'static`（例如持有 `Arc` 的快照），只有引用是借用的。
#[derive(Clone, Copy)]
pub struct BaseViews<'a> {
    /// 玩家域视图。
    pub player: &'a (dyn PlayerRead + 'static),
    /// 地形域视图。
    pub terrain: &'a (dyn TerrainRead + 'static),
    /// 容器域视图。
    pub containers: &'a (dyn ContainersRead + 'static),
    /// 掉落域视图。
    pub drops: &'a (dyn DropsRead + 'static),
    /// 放置前置条件（研究之类），由玩法包填入；没有就给 [`mw_runtime::action::OpenGate`]。
    pub gate: &'a dyn PlaceGate,
}

impl BaseViews<'_> {
    /// 权威眼位：脚底位置加当前姿态对应的眼高（潜行/站立）。玩家不在场为 `None`。
    pub fn eye(&self, player: u64) -> Option<[f32; 3]> {
        let pos = self.player.core(player)?.pose.pos;
        let cfg = mw_player::PlayerConfig::default();
        let eye = if self.player.crouching(player) {
            cfg.crouch_eye_height
        } else {
            cfg.eye_height
        };
        Some([pos[0] as f32, pos[1] as f32 + eye, pos[2] as f32])
    }

    /// 这名玩家的方块交互距离：默认值加身上饰品的加成。
    pub fn reach(&self, player: u64) -> f32 {
        let bonus = self.player.core(player).map_or(0, |c| {
            c.active().loadout(self.player.registry()).reach_bonus()
        });
        crate::reach::block_reach() + bonus as f32
    }

    /// 权威脚底位置。
    pub fn feet(&self, player: u64) -> Option<[f32; 3]> {
        let pos = self.player.core(player)?.pose.pos;
        Some(pos.map(|v| v as f32))
    }

    /// 当前模式背包的手持堆。
    pub(crate) fn held(&self, player: u64) -> Option<ItemStack> {
        self.player.core(player)?.active().held()
    }

    /// 玩家是否处于创造模式：放置不扣料，挖掘不掉落、不磨损、不查工具。
    pub(crate) fn creative(&self, player: u64) -> bool {
        self.player
            .core(player)
            .is_some_and(|c| c.mode == mw_mod_player::Mode::Creative)
    }

    /// 指定手的持有堆：0 主手，1 副手。
    pub(crate) fn held_in(&self, player: u64, hand: u8) -> Option<ItemStack> {
        let inv = self.player.core(player)?.active();
        match hand {
            0 => inv.held(),
            _ => inv.off_held(),
        }
    }

    fn inventory_stock(&self, player: u64, key: &ResKey) -> Option<i64> {
        let reg = self.player.registry();
        let inv = self.player.core(player)?.active();
        let sum: u64 = [&inv.inv, &inv.pack, &inv.off, &inv.grid]
            .into_iter()
            .flat_map(|i| i.slots().iter().flatten())
            .chain(inv.cursor.0.iter())
            .filter(|s| &res_key(reg, **s) == key)
            .map(|s| u64::from(s.count))
            .sum();
        Some(i64::try_from(sum).unwrap_or(i64::MAX))
    }
}

impl Lookup for BaseViews<'_> {
    fn revision(&self, scope: &Scope) -> Option<u64> {
        match (scope.domain, scope.key) {
            (PLAYER_ID, ScopeKey::Player(p)) => self.player.core(p).map(|_| self.player.rev(p)),
            (TERRAIN_ID, ScopeKey::Chunk(c)) => self.terrain.chunk_rev(c),
            (CONTAINERS_ID, ScopeKey::Block(pos)) => Some(self.containers.rev(pos)),
            (DROPS_ID, ScopeKey::Whole) => Some(self.drops.rev()),
            _ => None,
        }
    }

    fn stock(&self, place: &Place, key: &ResKey) -> Option<i64> {
        match *place {
            Place::Inventory(p) => self.inventory_stock(p, key),
            Place::Container(pos) => {
                let chest = self.containers.chest(pos)?;
                // 换算抽屉按两格视图计：小件总量与能换出的大件。
                let sum: u64 = mw_mod_containers::shown(chest, self.containers.pairs())
                    .into_iter()
                    .flatten()
                    .filter(|(k, _)| k == key)
                    .map(|(_, n)| u64::from(n))
                    .sum();
                Some(i64::try_from(sum).unwrap_or(i64::MAX))
            }
            Place::Ground(id) if id != 0 => {
                let pile = self.drops.get(id)?;
                Some(if &pile.key == key {
                    i64::from(pile.count)
                } else {
                    0
                })
            }
            _ => None,
        }
    }

    /// 容量由各域 `check` 与玩家域的顺序试放核对（包括磨损换件时腾出的格子），
    /// 这里不按物品键净和重复核对，否则会误拒换件。
    fn room(&self, _place: &Place, _key: &ResKey) -> Option<i64> {
        None
    }
}
