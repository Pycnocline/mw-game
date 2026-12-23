//! 战斗宿主：持有 [`CombatSystem`]，负责装入存档、旧布局导入、攻击结算与失效清理。

use super::data::{
    weapon_damage, BASE_MOB_HP, MOB_BLINKER_KIND, MOB_SHOCKER_KIND, MOB_WANDERER_KIND,
    SHOCK_POWDER_COUNT,
};
use super::knockback::KnockbackState;
use super::save::{decode, encode, LegacyData, Stored};
use super::spawn::Calm;
use crate::{CombatSnapshot, CombatSystem};
use mw_runtime::{ActorPose, System};
use std::collections::{BTreeMap, BTreeSet};

/// 宿主台账里一只生物的概况，导入旧存档时用。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActorInfo {
    /// 是否敌怪种类。
    pub is_mob: bool,
    /// 位置（毫米）。
    pub pos_mm: [i32; 3],
}

/// 按生物编号查台账。
pub trait ActorLookup {
    /// 台账里没有该编号返回 `None`。
    fn actor(&self, id: u64) -> Option<ActorInfo>;
}

/// 一次攻击的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strike {
    /// 战斗系统没有这只敌怪或拒绝了命令：攻击被吞掉，什么都不发生。
    Void,
    /// 目标处于受击无敌窗口内：不扣血、不击退。
    Immune,
    /// 命中，敌怪还活着。
    Hit,
    /// 命中并击倒。精英掉两份，其余一份，宿主移除生物并落掉落。
    Killed {
        /// 骨头数量。
        loot: u32,
        /// 震荡粉数量，只有震荡者掉。
        powder: u32,
        /// 精英词缀数；非精英为 0。宿主据此发精英奖励袋。
        affixes: u32,
    },
}

/// 战斗宿主。单机与服务端共用，规则没有第二份。
pub struct CombatHost {
    pub(super) sys: CombatSystem,
    seed: u64,
    /// 已结算到的游戏时刻（毫秒），整秒推进；不入存档，开档时取开档时刻。
    pub(super) settled_ms: u64,
    /// 受袭后待瞬移的瞬移幼体：编号到受袭时刻（毫秒）；下次推进追击时落点，不入存档。
    pub(super) blink_due: BTreeMap<u64, u64>,
    /// 世界进度阶段，决定工作犬是否出现；没有进度来源的宿主保持 0。不入存档。
    pub(super) stage: u8,
    /// 开局安稳期；默认没有。不入存档，由宿主每次开档时设。
    pub(super) calm: Calm,
    /// 刚复活的玩家键到庇护结束时刻（毫秒）；不入存档。
    pub(super) sheltered: BTreeMap<u64, u64>,
    /// 工作犬上次吠叫的时刻（毫秒）；不入存档。
    pub(super) bark_at: BTreeMap<u64, u64>,
    /// 击退、无敌与玩家攻速冷却；不入存档。
    pub(super) kb: KnockbackState,
}

impl CombatHost {
    /// 空宿主：再生只在受击时结算（与旧单机包一致）。
    pub fn new(seed: u64) -> Self {
        let mut host = Self {
            sys: CombatSystem::new(seed).expect("built-in mob table parses"),
            seed,
            settled_ms: 0,
            blink_due: BTreeMap::new(),
            stage: 0,
            calm: Calm::default(),
            sheltered: BTreeMap::new(),
            bark_at: BTreeMap::new(),
            kb: KnockbackState::default(),
        };
        host.send(0, "mode regen_on_hit 1");
        host
    }

    /// 装入存档并建宿主。当前布局直接还原；旧布局按生物编号到台账取种类与位置。
    pub fn open(
        seed: u64,
        now_ms: u64,
        bytes: Option<&[u8]>,
        actors: &dyn ActorLookup,
    ) -> Result<(Self, Option<String>), String> {
        let mut host = Self::new(seed);
        host.settled_ms = now_ms;
        let Some(bytes) = bytes else {
            return Ok((host, None));
        };
        match decode(bytes)? {
            Stored::Current(inner) => match host.sys.restore(3, &inner) {
                Ok(restored) => {
                    host.sys = restored;
                    Ok((host, None))
                }
                Err(e) => {
                    let mut empty = Self::new(seed);
                    empty.settled_ms = now_ms;
                    Ok((empty, Some(format!("combat state unreadable: {e}"))))
                }
            },
            Stored::Legacy(data) => {
                host.import_legacy(data, now_ms, actors);
                Ok((host, None))
            }
        }
    }

    /// 复制一份独立的宿主。服务端先在副本上结算攻击，提交成功后再换入，失败则丢弃。
    pub fn fork(&self) -> Self {
        let sys = CombatSystem::new(self.seed)
            .and_then(|fresh| fresh.restore(3, &self.sys.save()))
            .expect("own state restores");
        Self {
            sys,
            seed: self.seed,
            settled_ms: self.settled_ms,
            blink_due: self.blink_due.clone(),
            stage: self.stage,
            calm: self.calm,
            sheltered: self.sheltered.clone(),
            bark_at: self.bark_at.clone(),
            kb: self.kb.clone(),
        }
    }

    /// 世界种子。
    pub fn seed(&self) -> u64 {
        self.seed
    }
    /// 当前战场状态。
    pub fn view(&self) -> &CombatSnapshot {
        self.sys.view()
    }
    /// 当前布局的存档字节，单机与服务端同名同字节。
    pub fn save(&self) -> Vec<u8> {
        encode(&self.sys)
    }

    /// 发一条战斗命令；被拒只记日志，与旧单机包一致。
    pub(super) fn send(&mut self, now_ms: u64, text: &str) {
        if let Err(e) = self.sys.command(now_ms, text.as_bytes()) {
            eprintln!("combat system rejected command '{text}': {e}");
        }
    }

    /// 同 [`Self::send`]，返回命令的数值输出；被拒返回 `None`。
    pub(super) fn send_n(&mut self, now_ms: u64, text: &str) -> Option<u32> {
        match self.sys.command(now_ms, text.as_bytes()) {
            Ok(out) => out
                .get(..4)
                .map(|b| u32::from_le_bytes(b.try_into().expect("四字节"))),
            Err(e) => {
                eprintln!("combat system rejected command '{text}': {e}");
                None
            }
        }
    }

    /// 把一只没有战斗记录的生物按默认状态（基础生命、无词缀）登记。已有记录则不动。
    pub(super) fn adopt_default(&mut self, now_ms: u64, id: u64, pose: &ActorPose) {
        if self.view().enemies.contains_key(&id) {
            return;
        }
        let [x, y, z] = pose.pos_mm.map(|v| v.div_euclid(1_000));
        self.send(
            now_ms,
            &format!("adopt {id} {MOB_WANDERER_KIND} {x} {y} {z} {BASE_MOB_HP} {BASE_MOB_HP} 0 -"),
        );
    }

    /// 移除已不在世的敌怪记录，不计击倒数。`live` 是生物台账里活跃与停放的全部编号。
    pub fn sync_gone(&mut self, now_ms: u64, live: &BTreeSet<u64>) {
        let gone: Vec<u64> = self
            .view()
            .enemies
            .keys()
            .filter(|id| !live.contains(id))
            .copied()
            .collect();
        for id in gone {
            self.send(now_ms, &format!("despawn {id}"));
        }
        let gone_hounds: Vec<u64> = self
            .view()
            .later
            .hounds
            .keys()
            .filter(|id| !live.contains(id))
            .copied()
            .collect();
        for id in gone_hounds {
            self.send(now_ms, &format!("hound_drop {id}"));
            self.bark_at.remove(&id);
        }
        self.kb.prune_gone(live);
    }

    /// 玩家近战攻击一只敌怪：手持物决定伤害，无记录先登记，扣血后判是否击倒。
    pub fn strike(&mut self, now_ms: u64, id: u64, pose: &ActorPose, held: Option<&str>) -> Strike {
        self.hurt(now_ms, id, pose, weapon_damage(held))
    }

    /// 敌怪挨了 `damage` 点伤害，来源不限（近战、爆炸）。
    pub fn hurt(&mut self, now_ms: u64, id: u64, pose: &ActorPose, damage: u32) -> Strike {
        self.adopt_default(now_ms, id, pose);
        let Some((elite, shocker, blinker)) = self.view().enemies.get(&id).map(|e| {
            (
                e.elite.as_ref().map(|el| el.affixes.len() as u32),
                e.kind == MOB_SHOCKER_KIND,
                e.kind == MOB_BLINKER_KIND,
            )
        }) else {
            return Strike::Void;
        };
        if let Err(e) = self
            .sys
            .command(now_ms, format!("hit {id} {damage}").as_bytes())
        {
            eprintln!("combat system rejected attack: {e}");
            return Strike::Void;
        }
        if self.view().enemies.contains_key(&id) {
            // 瞬移幼体受袭后瞬移躲开，落点等下次推进时按地面选。
            if blinker {
                self.blink_due.insert(id, now_ms);
            }
            Strike::Hit
        } else {
            self.blink_due.remove(&id);
            Strike::Killed {
                // 瞬移幼体没有掉落表（loot.rs 里只有区域敌对生物与中立动物）。
                loot: if blinker {
                    0
                } else if elite.is_some() {
                    2
                } else {
                    1
                },
                powder: if shocker { SHOCK_POWDER_COUNT } else { 0 },
                affixes: elite.unwrap_or(0),
            }
        }
    }

    /// 旧布局导入：台账里没有的编号丢弃（旧包本就如此清理），种类不是敌怪的编号不导入。
    fn import_legacy(&mut self, data: LegacyData, now_ms: u64, actors: &dyn ActorLookup) {
        self.send(
            now_ms,
            &format!("spawn_state {} {}", data.spawn_counter, data.last_spawn_ms),
        );
        for m in data.mobs {
            let Some(info) = actors.actor(m.id) else {
                continue;
            };
            if !info.is_mob {
                eprintln!("combat record {} is not a hostile mob, not imported", m.id);
                continue;
            }
            let [x, y, z] = info.pos_mm.map(|v| v.div_euclid(1_000));
            let codes = if m.affixes.is_empty() {
                "-".to_owned()
            } else {
                m.affixes
                    .iter()
                    .map(u8::to_string)
                    .collect::<Vec<_>>()
                    .join(",")
            };
            let text = format!(
                "adopt {} {MOB_WANDERER_KIND} {x} {y} {z} {} {} {} {codes}",
                m.id, m.hp, m.max_hp, m.last_attack_ms
            );
            self.send(now_ms, &text);
            // 旧档的再生由词缀推出；两者不符说明数据来源不明，不保留这只。
            let regen = self
                .view()
                .enemies
                .get(&m.id)
                .map(|e| e.fighter.regen_per_s);
            if regen.is_some_and(|r| r != m.regen_per_s) {
                eprintln!(
                    "combat record {} regen does not match its affixes, not imported",
                    m.id
                );
                self.send(now_ms, &format!("despawn {}", m.id));
            }
        }
    }
}
