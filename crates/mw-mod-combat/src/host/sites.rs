//! 地面设施与新手保护的宿主接口：方块与设施对应、整秒结算、警报与保护期。
//! 宿主只告诉战斗宿主“这一格现在是什么方块”，规则在 `base:combat` 命令里。
use mw_runtime::Coord;

use super::driver::CombatHost;
use crate::TowerHit;
use mw_combat::tools_base_turrets_later::{Creature, Kind};

/// 单次结算最多补多少整秒，久未推进（读档、挂起）时不一次补完。
pub const MAX_CATCH_UP_STEPS: u64 = 30;

/// 由方块摆出来的设施种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SiteKind {
    /// 地面尖桩（`base:spike_stake`）。
    Spike,
    /// 捕兽夹（`base:snare_trap`）。
    Snare,
    /// 路障（`base:barricade`）。
    Barricade,
    /// 炮台护墙（`base:turret_wall`）。
    Wall,
    /// 警报器（`base:alarm_siren`）。
    Siren,
}

/// 方块名对应的设施，不是设施方块返回 `None`。
pub fn site_of(block: &str) -> Option<SiteKind> {
    Some(match block {
        "base:spike_stake" => SiteKind::Spike,
        "base:snare_trap" => SiteKind::Snare,
        "base:barricade" => SiteKind::Barricade,
        "base:turret_wall" => SiteKind::Wall,
        "base:alarm_siren" => SiteKind::Siren,
        _ => return None,
    })
}

impl SiteKind {
    /// 设施在战斗状态里的格：陷阱由踩在方块上的生物触发，记在方块上方一格，其余就是方块本格。
    fn cell(self, block: [Coord; 3]) -> [Coord; 3] {
        match self {
            Self::Spike | Self::Snare => [block[0], block[1] + 1, block[2]],
            _ => block,
        }
    }
    fn verb(self) -> &'static str {
        match self {
            Self::Spike => "spike",
            Self::Snare => "snare",
            Self::Barricade => "barricade",
            Self::Wall => "wall",
            Self::Siren => "siren",
        }
    }
}

/// 一次整秒结算的结果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settled {
    /// 守卫塔、尖桩与捕兽夹的命中。
    pub hits: Vec<TowerHit>,
    /// 被击倒的敌人：编号与骨头数量（精英两份，其余一份，与 [`super::Strike::Killed`] 一致），宿主移除生物并落掉落。
    pub killed: Vec<(u64, u32)>,
    /// 本次推进过整秒时，各警报器应通知的玩家。
    pub alerted: Vec<([Coord; 3], Vec<u64>)>,
}

impl CombatHost {
    /// 战斗状态里登记的全部设施，位置是方块位置（与 [`Self::sync_block`] 同一坐标）。
    pub fn sites(&self) -> Vec<([Coord; 3], SiteKind)> {
        let l = &self.view().later;
        let up = |p: [Coord; 3]| [p[0], p[1] - 1, p[2]];
        let mut out: Vec<_> = l
            .sites
            .spikes
            .iter()
            .map(|&p| (up(p), SiteKind::Spike))
            .collect();
        out.extend(l.snares.keys().map(|&p| (up(p), SiteKind::Snare)));
        out.extend(l.sites.barricades.keys().map(|&p| (p, SiteKind::Barricade)));
        out.extend(l.sites.walls.keys().map(|&p| (p, SiteKind::Wall)));
        out.extend(l.sites.sirens.keys().map(|&p| (p, SiteKind::Siren)));
        out
    }

    /// 宿主报告某格方块现在的名字（空气或非设施方块传其名字即可）：对不上的旧设施拆掉，新设施登记。
    /// 重复调用无副作用，所以单机按方块事件调，服务端按区块扫描调，都是同一个入口。
    pub fn sync_block(&mut self, now_ms: u64, block_pos: [Coord; 3], block: &str) {
        let want = site_of(block);
        if want.is_none()
            && self.view().later.sites.is_empty()
            && self.view().later.snares.is_empty()
        {
            return;
        }
        let have = self
            .sites()
            .into_iter()
            .find(|&(p, _)| p == block_pos)
            .map(|(_, k)| k);
        if have == want {
            return;
        }
        if let Some(kind) = have {
            let [x, y, z] = kind.cell(block_pos);
            self.send(now_ms, &format!("site_remove {x} {y} {z}"));
        }
        if let Some(kind) = want {
            let [x, y, z] = kind.cell(block_pos);
            self.send(now_ms, &format!("{} {x} {y} {z}", kind.verb()));
        }
    }

    /// 推进整秒结算到 `now_ms`：每个整秒边界结算一次，与调用频率无关。返回命中与倒下的敌人；
    /// `players` 是玩家键与所在整格，用来算警报。
    pub fn settle(&mut self, now_ms: u64, players: &[(u64, [Coord; 3])]) -> Settled {
        let mut out = Settled::default();
        let elite: Vec<u64> = self
            .view()
            .enemies
            .iter()
            .filter(|(_, e)| e.elite.is_some())
            .map(|(&id, _)| id)
            .collect();
        let before = self.settled_ms;
        let floor = now_ms.saturating_sub(MAX_CATCH_UP_STEPS * 1000);
        self.settled_ms = self.settled_ms.max(floor);
        while self.settled_ms.saturating_add(1000) <= now_ms {
            self.settled_ms += 1000;
            for hit in self.sys.settle(self.settled_ms) {
                if hit.killed {
                    let loot = if elite.contains(&hit.target) { 2 } else { 1 };
                    out.killed.push((hit.target, loot));
                }
                out.hits.push(hit);
            }
        }
        if self.settled_ms > before {
            out.alerted = self.siren_alerts(players);
        }
        if !self.view().later.loot.is_empty() {
            self.send(now_ms, "take_loot");
        }
        out
    }

    /// 玩家键 `key` 的保护是否已过：第一次见到时登记进入时刻，保护期内返回 `false`。
    pub(super) fn admit(&mut self, now_ms: u64, key: u64) -> bool {
        self.ensure_joined(now_ms, key);
        if self.sheltered.get(&key).is_some_and(|&end| now_ms < end) {
            return false;
        }
        self.view()
            .later
            .protection_of(key)
            .is_none_or(|p| p.hostile_may_target(now_ms))
    }

    fn ensure_joined(&mut self, now_ms: u64, key: u64) {
        if !self.view().later.protection.contains_key(&key) {
            self.send(now_ms, &format!("join {key} {now_ms}"));
        }
    }

    /// 玩家复活：`shelter_ms` 毫秒内敌怪不盯他，好离开守在复活点旁的怪；自己先出手就提前结束。
    pub fn player_revived(&mut self, now_ms: u64, key: u64, shelter_ms: u64) {
        self.sheltered
            .insert(key, now_ms.saturating_add(shelter_ms));
    }

    /// 玩家打出一击：保护期内的第一击提前结束保护，复活后的庇护也一样。
    pub fn player_struck(&mut self, now_ms: u64, key: u64) {
        self.sheltered.remove(&key);
        self.ensure_joined(now_ms, key);
        self.send(now_ms, &format!("strike {key} {now_ms}"));
    }

    /// 各警报器应通知的玩家：只有收到信号的警报器出声，范围内的玩家各得一条。
    /// 警报器没有供电接线时不会响（待接电力）。
    pub fn siren_alerts(&self, players: &[(u64, [Coord; 3])]) -> Vec<([Coord; 3], Vec<u64>)> {
        let seen: Vec<_> = players
            .iter()
            .map(|&(id, pos)| Creature {
                id,
                pos,
                kind: Kind::Player,
            })
            .collect();
        self.view().later.sites.alerts(&seen)
    }

    /// 给警报器通或断信号。
    pub fn siren_power(&mut self, now_ms: u64, block_pos: [Coord; 3], on: bool) {
        let [x, y, z] = block_pos;
        self.send(now_ms, &format!("siren_power {x} {y} {z} {}", u8::from(on)));
    }
}
