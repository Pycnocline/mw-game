//! 个体畜牧状态：挤奶与剪毛冷却、手喂繁殖、幼体成长及散养家禽定时产蛋。
//! 所有时间均为整数毫秒，不读取系统时钟、不使用线程或浮点。

use crate::host::*;
use crate::pasture::species_index;
use mw_runtime::Coord;
use std::collections::{BTreeMap, BTreeSet};

/// 挤奶冷却时长，毫秒。
pub const MILK_COOLDOWN_MS: u64 = 60_000;
/// 剪毛冷却时长，毫秒。
pub const SHEAR_COOLDOWN_MS: u64 = 60_000;
/// 单次剪毛掉落绒毛数量。
pub const SHEAR_YIELD: u32 = 2;
/// 手喂进入繁殖意愿的持续时长，毫秒。
pub const LOVE_DURATION_MS: u64 = 30_000;
/// 配对繁殖后的冷却时长，毫秒。
pub const BREED_COOLDOWN_MS: u64 = 60_000;
/// 手喂繁殖配对的最大距离，毫米。
pub const BREED_RADIUS_MM: i64 = 8_000;
/// 散养成年家禽产蛋间隔，毫秒。
pub const EGG_LAY_INTERVAL_MS: u64 = 120_000;
/// 直接手喂繁殖出生幼体的默认成长期，毫秒。
pub const DIRECT_JUVENILE_MS: u64 = 30_000;

/// 单只牲畜的个体状态记录。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AnimalRecord {
    /// 幼体成年时刻（毫秒），不大于当前时刻表示成年。
    pub juvenile_until_ms: Option<u64>,
    /// 繁殖意愿过期时刻（毫秒）。
    pub love_until_ms: Option<u64>,
    /// 繁殖冷却结束时刻（毫秒）。
    pub breed_cooldown_ms: u64,
    /// 挤奶冷却结束时刻（毫秒）。
    pub milk_cooldown_ms: u64,
    /// 剪毛冷却结束时刻（毫秒）。
    pub shear_cooldown_ms: u64,
    /// 散养家禽下一次产蛋时刻（毫秒）。
    pub next_egg_ms: Option<u64>,
}

/// 对牲畜使用手持物品的交互结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum AnimalUse {
    /// 成功挤奶。
    Milked { item: &'static str, count: u32 },
    /// 成功剪毛。
    Sheared { item: &'static str, count: u32 },
    /// 喂食成功，进入繁殖意愿。
    FedLove,
    /// 与附近配偶配对并产下幼体。
    Bred { baby_id: u64 },
    /// 喂食幼体，剩余成长期缩短 25%。
    FedJuvenile { remaining_ms: u64, matured: bool },
    /// 幼体尚不能挤奶或剪毛。
    Juvenile { remaining_ms: u64 },
    /// 挤奶、剪毛或繁殖仍在冷却中。
    Cooldown { remaining_ms: u64 },
    /// 已处于繁殖意愿中。
    AlreadyInLove,
    /// 未触发任何畜牧交互。
    Ignored,
}

/// 牲畜当前只读状态摘要。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AnimalStatus {
    /// 幼体剩余成长期（毫秒），成年为 `None`。
    pub juvenile_remaining_ms: Option<u64>,
    /// 是否处于繁殖意愿中。
    pub in_love: bool,
    /// 剩余挤奶冷却（毫秒）。
    pub milk_cooldown_ms: u64,
    /// 剩余剪毛冷却（毫秒）。
    pub wool_cooldown_ms: u64,
}

/// 全部受追踪牲畜的个体状态表，按生物编号有序存档。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Livestock {
    pub(crate) records: BTreeMap<u64, AnimalRecord>,
}

fn dist_sq(a: [Coord; 3], b: [Coord; 3]) -> i128 {
    (0..3)
        .map(|i| (i128::from(a[i]) - i128::from(b[i])).pow(2))
        .sum()
}
fn mid_mm(a: [Coord; 3], b: [Coord; 3]) -> [Coord; 3] {
    [0, 1, 2].map(|i| (i64::from(a[i]) + i64::from(b[i])).div_euclid(2) as Coord)
}
fn harvest(slot: &mut u64, step: u64, now: u64, ok: AnimalUse) -> AnimalUse {
    if *slot > now {
        return AnimalUse::Cooldown {
            remaining_ms: *slot - now,
        };
    }
    *slot = now.saturating_add(step);
    ok
}

impl Livestock {
    /// 登记一只新生幼体。
    pub fn register_juvenile(&mut self, id: u64, now: u64, duration_ms: u64) {
        if duration_ms > 0 {
            self.records.entry(id).or_default().juvenile_until_ms =
                Some(now.saturating_add(duration_ms));
        }
    }
    /// 记录一对成年牲畜已完成配对繁殖并登记幼体。
    pub fn mark_bred_pair(&mut self, a: u64, b: u64, baby_id: u64, now: u64) {
        let cd = now.saturating_add(BREED_COOLDOWN_MS);
        for id in [a, b] {
            let r = self.records.entry(id).or_default();
            (r.love_until_ms, r.breed_cooldown_ms) = (None, cd);
        }
        self.register_juvenile(baby_id, now, DIRECT_JUVENILE_MS);
    }
    /// 移除指定生物的个体状态。
    pub fn remove(&mut self, actor_id: u64) {
        self.records.remove(&actor_id);
    }
    /// 查询指定生物在 `now` 的状态摘要。
    pub fn status(&self, id: u64, now: u64) -> AnimalStatus {
        let Some(r) = self.records.get(&id) else {
            return AnimalStatus::default();
        };
        AnimalStatus {
            juvenile_remaining_ms: r.juvenile_until_ms.filter(|&t| t > now).map(|t| t - now),
            in_love: r.love_until_ms.is_some_and(|t| t > now),
            milk_cooldown_ms: r.milk_cooldown_ms.saturating_sub(now),
            wool_cooldown_ms: r.shear_cooldown_ms.saturating_sub(now),
        }
    }
    fn is_juvenile(&self, id: u64, now: u64) -> bool {
        self.records
            .get(&id)
            .is_some_and(|r| r.juvenile_until_ms.is_some_and(|t| t > now))
    }
    fn can_pair(&self, s: &Stray, species: &str, now: u64) -> bool {
        s.species == species
            && self.records.get(&s.id).is_some_and(|r| {
                r.juvenile_until_ms.is_none_or(|t| t <= now)
                    && r.breed_cooldown_ms <= now
                    && r.love_until_ms.is_some_and(|t| t > now)
            })
    }
    fn mate_for(
        &self,
        me: &Stray,
        pool: &[Stray],
        skip: &BTreeSet<u64>,
        now: u64,
    ) -> Option<(u64, [Coord; 3])> {
        let max_sq = i128::from(BREED_RADIUS_MM).pow(2);
        pool.iter()
            .filter(|s| {
                s.id != me.id && !skip.contains(&s.id) && self.can_pair(s, &me.species, now)
            })
            .filter_map(|s| {
                let d = dist_sq(me.pos_mm, s.pos_mm);
                (d <= max_sq).then_some((d, s.id, s.pos_mm))
            })
            .min_by_key(|&(d, id, _)| (d, id))
            .map(|(_, id, pos)| (id, mid_mm(me.pos_mm, pos)))
    }
    /// 对一只牲畜执行手持物品交互。
    pub(crate) fn interact(
        &mut self,
        id: u64,
        species: &str,
        held: &str,
        now: u64,
        host: &mut dyn PastureHost,
    ) -> AnimalUse {
        if species_index(species).is_none() {
            return AnimalUse::Ignored;
        }
        if let Some(rem) = self.status(id, now).juvenile_remaining_ms {
            if held == FODDER_ITEM {
                let remaining_ms = rem.saturating_sub((rem / 4).max(1));
                let matured = remaining_ms == 0;
                self.records.entry(id).or_default().juvenile_until_ms =
                    (!matured).then(|| now.saturating_add(remaining_ms));
                return AnimalUse::FedJuvenile {
                    remaining_ms,
                    matured,
                };
            }
            return match (held, species) {
                (BUCKET_ITEM, ANIMAL_DAIRY_KIND) | (SHEARS_ITEM, ANIMAL_FLEECE_KIND) => {
                    AnimalUse::Juvenile { remaining_ms: rem }
                }
                _ => AnimalUse::Ignored,
            };
        }
        let milk = AnimalUse::Milked {
            item: MILK_ITEM,
            count: 1,
        };
        let shear = AnimalUse::Sheared {
            item: FLEECE_ITEM,
            count: SHEAR_YIELD,
        };
        match (held, species) {
            (BUCKET_ITEM, ANIMAL_DAIRY_KIND) => {
                let r = self.records.entry(id).or_default();
                harvest(&mut r.milk_cooldown_ms, MILK_COOLDOWN_MS, now, milk)
            }
            (SHEARS_ITEM, ANIMAL_FLEECE_KIND) => {
                let r = self.records.entry(id).or_default();
                harvest(&mut r.shear_cooldown_ms, SHEAR_COOLDOWN_MS, now, shear)
            }
            (FODDER_ITEM, _) => self.feed_adult(id, species, now, host),
            _ => AnimalUse::Ignored,
        }
    }
    fn feed_adult(
        &mut self,
        id: u64,
        species: &str,
        now: u64,
        host: &mut dyn PastureHost,
    ) -> AnimalUse {
        if let Some(r) = self.records.get(&id) {
            if r.breed_cooldown_ms > now {
                return AnimalUse::Cooldown {
                    remaining_ms: r.breed_cooldown_ms - now,
                };
            }
            if r.love_until_ms.is_some_and(|t| t > now) {
                return AnimalUse::AlreadyInLove;
            }
        }
        let strays = host.strays();
        let none = BTreeSet::new();
        if let Some((mate_id, mid)) = strays
            .iter()
            .find(|s| s.id == id && s.species == species)
            .and_then(|me| self.mate_for(me, &strays, &none, now))
        {
            if let Some(baby_id) = host.spawn(species, mid) {
                self.mark_bred_pair(id, mate_id, baby_id, now);
                return AnimalUse::Bred { baby_id };
            }
        }
        self.records.entry(id).or_default().love_until_ms =
            Some(now.saturating_add(LOVE_DURATION_MS));
        AnimalUse::FedLove
    }
    /// 推进全部个体状态：过期计时器、配对繁殖以及散养成年家禽产蛋。
    pub(crate) fn advance(&mut self, now: u64, penned: &BTreeSet<u64>, host: &mut dyn PastureHost) {
        self.records.retain(|_, r| {
            r.juvenile_until_ms = r.juvenile_until_ms.filter(|&t| t > now);
            r.love_until_ms = r.love_until_ms.filter(|&t| t > now);
            r.breed_cooldown_ms *= u64::from(r.breed_cooldown_ms > now);
            r.milk_cooldown_ms *= u64::from(r.milk_cooldown_ms > now);
            r.shear_cooldown_ms *= u64::from(r.shear_cooldown_ms > now);
            r.juvenile_until_ms.is_some()
                || r.love_until_ms.is_some()
                || r.next_egg_ms.is_some()
                || r.breed_cooldown_ms | r.milk_cooldown_ms | r.shear_cooldown_ms != 0
        });
        let mut strays = host.strays();
        strays.sort_by_key(|s| s.id);
        let mut paired = BTreeSet::new();
        for i in 0..strays.len() {
            let a = &strays[i];
            if paired.contains(&a.id)
                || species_index(&a.species).is_none()
                || !self.can_pair(a, &a.species, now)
            {
                continue;
            }
            if let Some((b_id, mid)) = self.mate_for(a, &strays[i + 1..], &paired, now) {
                if let Some(baby_id) = host.spawn(&a.species, mid) {
                    self.mark_bred_pair(a.id, b_id, baby_id, now);
                    paired.extend([a.id, b_id]);
                }
            }
        }
        for s in &strays {
            if s.species == ANIMAL_FOWL_KIND
                && !penned.contains(&s.id)
                && !self.is_juvenile(s.id, now)
            {
                let r = self.records.entry(s.id).or_default();
                if r.next_egg_ms.is_some_and(|due| now >= due) {
                    host.drop_item(s.pos_mm.map(|v| v.div_euclid(1_000)), EGG_ITEM, 1);
                }
                if r.next_egg_ms.is_none_or(|due| now >= due) {
                    r.next_egg_ms = Some(now.saturating_add(EGG_LAY_INTERVAL_MS));
                }
            }
        }
    }
}
