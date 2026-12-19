//! 敌对生物、精英、守卫塔的整秒结算。玩家身份由宿主校验，命令只接受宿主算好的伤害。
//!
//! `spawn id 生物名 x y z 基础生命 光照 离基地距离` 接收已选地点，按世界种子判精英。
//! `turret x y z 等级 初始电量`、`charge x y z 电量` 操作炮塔。 `move id x y z` 更新位置。
//! `hit id 伤害` 立即扣除生命，整秒结算不会再次扣除命令伤害。倒下的目标立即移出索敌表。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]
mod manifest;
pub use manifest::MANIFEST;
mod codec;
use mw_combat::{
    can_spawn_hostile, elite_roll, judge, pick_affixes, Elite, Fighter, MobTable, Target, Turret,
    TurretStatus, MOBS_JSON,
};
use mw_runtime::{BuildError, Builder, Context, Module, System, Wake};
use std::collections::BTreeMap;

/// 战斗系统、命令和存档域名。
pub const COMBAT_ID: &str = "base:combat";
/// 从规则表装入敌对生物和炮塔。
pub struct CombatModule;
impl Module for CombatModule {
    fn id(&self) -> &'static str {
        COMBAT_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let table =
            MobTable::from_json(MOBS_JSON).map_err(|e| BuildError::Invalid(format!("{e:?}")))?;
        let reg = b.registry();
        reg.kind("entity");
        reg.ids(
            "entity",
            table.kinds.iter().flat_map(|k| {
                std::iter::once(k.id.clone()).chain(k.variants.iter().map(|v| v.id.clone()))
            }),
        )?;
        reg.kind("block");
        reg.ids(
            "block",
            ["base:guard_turret_t1", "base:guard_turret_t2"].map(str::to_owned),
        )?;
        b.system(Combat {
            seed: b.seed(),
            table,
            state: Default::default(),
        })
    }
}
/// 存活敌对生物。没有精英词缀时沿用基础生命。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hostile {
    /// 生物或变体的稳定名。
    pub kind: String,
    /// 整格位置。
    pub pos: [i32; 3],
    /// 判定结果及词缀。
    pub elite: Option<Elite>,
    /// 当前与最大生命、每秒再生。
    pub fighter: Fighter,
}
/// 炮塔实际命中的伤害通知，不承担再次扣除生命的职责。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TowerHit {
    /// 结算时刻。
    pub at_ms: u64,
    /// 炮塔所在位置。
    pub origin: [i32; 3],
    /// 目标实体编号。
    pub target: u64,
    /// 实际扣除的生命。
    pub damage: u32,
    /// 此次命中是否击倒目标。
    pub killed: bool,
}
/// 只读战场状态。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CombatSnapshot {
    /// 全部存活敌人。
    pub enemies: BTreeMap<u64, Hostile>,
    /// 各炮塔的剩余电量与开火状态。
    pub towers: BTreeMap<[i32; 3], Turret>,
    /// 击倒数，包含外部攻击与炮塔伤害。
    pub kills: u64,
    /// 下一次结算时刻。无活动则休眠。
    pub due_ms: Option<u64>,
}
struct Combat {
    seed: u64,
    table: MobTable,
    state: CombatSnapshot,
}
fn num<T: std::str::FromStr>(s: &str) -> Result<T, String> {
    s.parse().map_err(|_| "数值无效".into())
}
fn pos(x: &str, y: &str, z: &str) -> Result<[i32; 3], String> {
    Ok([num(x)?, num(y)?, num(z)?])
}

impl Combat {
    fn known(&self, key: &str) -> bool {
        self.table
            .kinds
            .iter()
            .any(|k| k.id == key || k.variants.iter().any(|v| v.id == key))
    }
    fn apply(&mut self, text: &str) -> Result<u32, String> {
        let words: Vec<_> = text.split_ascii_whitespace().collect();
        match words.as_slice() {
            ["spawn", id, key, x, y, z, base, light, dist] => {
                let id = num(id)?;
                let base: u32 = num(base)?;
                if base == 0
                    || !can_spawn_hostile(num(light)?)
                    || !self.known(key)
                    || self.state.enemies.contains_key(&id)
                {
                    return Err("生成条件不满足".into());
                }
                let roll = |n| judge(self.seed, &[id, n]);
                let elite = elite_roll(true, num(dist)?, roll(0)).then(|| Elite {
                    affixes: pick_affixes(roll(1), roll(2), roll(3)),
                });
                let max_hp = elite.as_ref().map_or(base, |e| e.max_hp(base));
                let regen_per_s = elite.as_ref().map_or(0, Elite::regen_per_s);
                self.state.enemies.insert(
                    id,
                    Hostile {
                        kind: key.to_string(),
                        pos: pos(x, y, z)?,
                        elite,
                        fighter: Fighter {
                            hp: max_hp,
                            max_hp,
                            regen_per_s,
                        },
                    },
                );
                Ok(max_hp)
            }
            ["turret", x, y, z, tier, energy] => {
                let p = pos(x, y, z)?;
                let tier = num(tier)?;
                if !matches!(tier, 1 | 2) || self.state.towers.contains_key(&p) {
                    return Err("炮塔位置或等级无效".into());
                }
                let mut t = Turret::new(tier, u32::MAX);
                let added = t.charge(num(energy)?);
                self.state.towers.insert(p, t);
                Ok(added)
            }
            ["charge", x, y, z, n] => Ok(self
                .state
                .towers
                .get_mut(&pos(x, y, z)?)
                .ok_or("没有炮塔")?
                .charge(num(n)?)),
            ["move", id, x, y, z] => {
                self.state
                    .enemies
                    .get_mut(&num::<u64>(id)?)
                    .ok_or("敌人不存在")?
                    .pos = pos(x, y, z)?;
                Ok(0)
            }
            ["hit", id, n] => {
                let id = num::<u64>(id)?;
                let n = num(n)?;
                if n == 0 {
                    return Err("伤害不能为零".into());
                }
                self.state.enemies.get(&id).ok_or("敌人不存在")?;
                Ok(self.state.damage(id, n).0)
            }
            _ => Err("战斗命令无效".into()),
        }
    }
}
impl CombatSnapshot {
    fn wake(&self) -> Wake {
        self.due_ms.map_or(Wake::Idle, Wake::At)
    }
    fn damage(&mut self, id: u64, n: u32) -> (u32, bool) {
        let target = self.enemies.get_mut(&id).expect("索敌结果仍存活");
        let loss = n.min(target.fighter.hp);
        target.fighter.hp -= loss;
        let killed = target.fighter.hp == 0;
        if killed {
            self.enemies.remove(&id);
            self.kills = self.kills.saturating_add(1);
        }
        (loss, killed)
    }
    fn needs_regen(&self) -> bool {
        self.enemies
            .values()
            .any(|e| e.fighter.hp < e.fighter.max_hp && e.fighter.regen_per_s > 0)
    }
}

impl System for Combat {
    type Snapshot = CombatSnapshot;
    fn name(&self) -> &'static str {
        COMBAT_ID
    }
    fn writes(&self) -> &[&'static str] {
        &["base:hostile_health", "base:turret_energy"]
    }
    fn first_wake(&self) -> Wake {
        Wake::Idle
    }
    fn wake_after_command(&self, _: u64) -> Option<Wake> {
        Some(self.state.wake())
    }
    fn command(&mut self, now: u64, bytes: &[u8]) -> Result<Vec<u8>, String> {
        let due = now.checked_add(1000).ok_or("战斗时钟溢出")?;
        let n = self.apply(std::str::from_utf8(bytes).map_err(|_| "战斗命令须为 UTF-8")?)?;
        let s = &mut self.state;
        if (!s.enemies.is_empty() && !s.towers.is_empty()) || s.needs_regen() {
            s.due_ms.get_or_insert(due);
        }
        Ok(n.to_le_bytes().to_vec())
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let s = &mut self.state;
        let now = ctx.now_ms();
        let mut targets: Vec<_> = s
            .enemies
            .iter()
            .map(|(&id, e)| Target {
                id,
                pos: e.pos,
                hostile: true,
            })
            .collect();
        for origin in s.towers.keys().copied().collect::<Vec<_>>() {
            let shots = s
                .towers
                .get_mut(&origin)
                .unwrap()
                .tick(1000, origin, &targets);
            for shot in shots {
                let (damage, killed) = s.damage(shot.target, shot.damage);
                if killed {
                    targets.retain(|t| t.id != shot.target);
                }
                ctx.emit(TowerHit {
                    at_ms: now,
                    origin,
                    target: shot.target,
                    damage,
                    killed,
                });
            }
        }
        for enemy in s.enemies.values_mut() {
            enemy.fighter.second(0);
        }
        s.due_ms = if s.needs_regen()
            || s.towers
                .values()
                .any(|t| t.status() == TurretStatus::Firing)
        {
            now.checked_add(1000)
        } else {
            None
        };
        ctx.changed();
        s.wake()
    }
    fn snapshot(&self) -> CombatSnapshot {
        self.state.clone()
    }
    fn save(&self) -> Vec<u8> {
        self.encode()
    }
    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != self.version() {
            return Err("未知战斗版本".into());
        }
        self.decode(bytes)
    }
}
