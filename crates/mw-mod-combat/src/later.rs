//! 工具与装备后期的战斗状态：变种特性、守护生物与新手保护、掉落、后期守卫塔与捕兽夹。
use mw_combat::tools_base_turrets_later::{Creature, Kind, SnareTrap, Tower};
use mw_combat::tools_hostile_fauna_later::{mob_drops, mob_zone, Zone};
use mw_combat::tools_mob_variants_later::Trait;
use mw_combat::tools_neutral_anger_later::SpawnProtection;
use mw_combat::{AngerBoard, MobTable};
use mw_runtime::Coord;
use std::collections::BTreeMap;

/// 震荡者的生物种类名：不在怪物表里，宿主刷出后按它登记。
pub const SHOCKER_KIND: &str = "base:mob_shocker";

/// 瞬移幼体的生物种类名：中立生物，不在怪物表里，宿主刷出后按它登记。
pub const BLINKER_KIND: &str = "base:mob_blinker";

/// 工作犬的生物种类名：中立的可驯服动物，不在怪物表里。
pub const HOUND_KIND: &str = "base:fauna_work_hound";

/// 一只敌对生物倒下后待宿主取走的掉落。数量由宿主按配置决定，这里只给物品与“少量”标记。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loot {
    /// 倒下的实体编号。
    pub entity: u64,
    /// 倒下时的生物或变种名。
    pub kind: String,
    /// 倒下时的整格位置。
    pub pos: [Coord; 3],
    /// 物品 id 与是否只掉少量。
    pub items: Vec<(String, bool)>,
}

/// 后期规则的持久状态，随 `base:combat` 域存档。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Later {
    /// 每种基础生物取到的特性（生物名到特性）。
    pub traits: BTreeMap<String, Trait>,
    /// 守护生物的转敌对表。
    pub anger: AngerBoard,
    /// 宿主登记的守护生物：编号到（种类，位置）。
    pub guards: BTreeMap<u64, (String, [Coord; 3])>,
    /// 玩家编号到新手保护：（进入时刻，是否已出手）。
    pub protection: BTreeMap<u64, (u64, bool)>,
    /// 后期守卫塔。
    pub rigs: BTreeMap<[Coord; 3], Tower>,
    /// 捕兽夹。
    pub snares: BTreeMap<[Coord; 3], SnareTrap>,
    /// 待取走的掉落。
    pub loot: Vec<Loot>,
    /// 尖桩、路障、护墙、警报器与敌人的移动限制。
    pub sites: crate::sites::Sites,
    /// 工作犬：生物编号到驯服进度与倒下计时。
    pub hounds: BTreeMap<u64, mw_combat::Hound>,
}

impl Later {
    /// 重建保护状态：未出手则只记进入时刻，已出手则在进入时刻补一击。
    pub fn protection_of(&self, player: u64) -> Option<SpawnProtection> {
        let &(joined, struck) = self.protection.get(&player)?;
        let mut p = SpawnProtection::new(joined);
        if struck {
            p.on_player_strike(joined);
        }
        Some(p)
    }
    /// 有守卫塔能开火且场上有敌人时，下一整秒仍须结算。
    pub fn firing(&self, enemies: bool) -> bool {
        enemies
            && self
                .rigs
                .values()
                .any(|t| t.energy() >= t.shot_energy() || t.reserve() > 0)
    }
    /// 有会在结算时动作的后期设施。
    pub fn armed(&self) -> bool {
        !self.rigs.is_empty() || !self.snares.is_empty() || self.sites.armed()
    }
    /// 倒下的敌人按掉落表出货；种类按变种回溯到所属生物。
    pub fn drop_loot(&mut self, table: &MobTable, entity: u64, kind: &str, pos: [Coord; 3]) {
        let parent = parent_of(table, kind);
        let items: Vec<_> = mob_drops(parent)
            .into_iter()
            .map(|d| (d.item.to_owned(), d.few))
            .collect();
        if !items.is_empty() {
            self.loot.push(Loot {
                entity,
                kind: kind.to_owned(),
                pos,
                items,
            });
        }
    }
}

/// 变种回溯到基础生物名，不在表里原样返回。
pub fn parent_of<'a>(table: &'a MobTable, kind: &'a str) -> &'a str {
    table
        .kinds
        .iter()
        .find(|k| k.id == kind || k.variants.iter().any(|v| v.id == kind))
        .map_or(kind, |k| k.id.as_str())
}

/// 守卫塔与捕兽夹看到的生物类别：精英优先，其余按掉落表分区。
pub fn creature_kind(table: &MobTable, e: &crate::Hostile) -> Kind {
    if e.elite.is_some() {
        return Kind::Elite;
    }
    match mob_zone(parent_of(table, &e.kind)) {
        Some(Zone::Cave) => Kind::Cave,
        _ => Kind::Surface,
    }
}

/// 全部敌人的快照，供后期设施选敌。
pub fn creatures(table: &MobTable, enemies: &BTreeMap<u64, crate::Hostile>) -> Vec<Creature> {
    enemies
        .iter()
        .map(|(&id, e)| Creature {
            id,
            pos: e.pos,
            kind: creature_kind(table, e),
        })
        .collect()
}
