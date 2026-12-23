//! 敌对生物、精英、守卫塔的整秒结算。玩家身份由宿主校验，命令只接受宿主算好的伤害。
//!
//! `spawn id 生物名 x y z 基础生命 光照 离基地距离` 接收已选地点，按世界种子判精英。
//! `turret x y z 等级 初始电量`、`charge x y z 电量` 操作炮塔。 `move id x y z` 更新位置。
//! `hit id 伤害` 立即扣除生命，整秒结算不会再次扣除命令伤害。倒下的目标立即移出索敌表。
//!
//! 单机宿主另用四条命令，保留旧单机战斗包的玩家可见行为（见 `docs/design/foundation/combat-migration.md`）：
//! `spawn_at id 生物名 x y z 序号 离基地距离 时刻` 按旧骰序刷怪（基础生命 10，已由宿主判过光照），并记下刷怪计数与时刻。
//! `attacked id 时刻` 记录最近一次攻击玩家的时刻。
//! `adopt id 生物名 x y z 生命 上限 攻击时刻 词缀` 导入旧存档中的敌人，词缀为逗号分隔的编号 0–5 或 `-`。
//! `spawn_state 计数 时刻` 直接设置刷怪计数与时刻（宿主刷怪失败仍要消耗序号）。
//! `despawn id` 移出已不在世的敌人，不计击倒数。
//! `mode regen_on_hit 0|1` 为 1 时，再生只在受击时结算，不再每整秒结算。
//!
//! 工具与装备后期命令（见 [`later`]）：`trait 生物名 特性` 给一种生物取变种特性；
//! `spawn_biome id 名 x y z 序号 距离 时刻 地区 区域档位` 刷怪并叠特性与地区变种；
//! `guard id 种类 x y z`、`unguard id`、`dig 方块 x y z 时刻`、`angry id 时刻` 走守护生物转敌对；
//! `join 玩家 时刻`、`strike 玩家 时刻`、`may_target 玩家 时刻` 为新手保护；
//! `rig x y z 等级 容量`、`rig_up`、`rig_expander`、`rig_target`、`rig_charge` 操作后期守卫塔；
//! `snare x y z`、`rearm x y z` 操作捕兽夹；`take_loot` 清空已读走的掉落。
//! 地面设施（见 [`sites`]）：`spike|barricade|wall|siren x y z`、`siren_power`、`site_remove`、`site_hit`、`site_repair`，
//! `root`、`slow` 记敌人的定身与减速；宿主每整秒调 [`CombatSystem::settle`] 结算尖桩、捕兽夹与守卫塔。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]
use mw_runtime::Coord;
mod manifest;
pub use manifest::MANIFEST;
mod codec;
mod commands;
pub mod host;
pub mod later;
mod later_cmds;
mod later_codec;
pub mod sites;
mod sites_cmds;
use mw_combat::{
    can_spawn_hostile, elite_roll, judge, pick_affixes, Affix, Elite, Fighter, MobTable, Target,
    Turret, TurretStatus, MOBS_JSON,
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
        b.system(CombatSystem {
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
    pub pos: [Coord; 3],
    /// 判定结果及词缀。
    pub elite: Option<Elite>,
    /// 当前与最大生命、每秒再生。
    pub fighter: Fighter,
    /// 最近一次攻击玩家的时刻（毫秒）。
    pub last_attack_ms: u64,
    /// 所属生物取到的变种特性。
    pub trait_: Option<mw_combat::tools_mob_variants_later::Trait>,
    /// 刷出时所在的地区变种。
    pub biome: Option<mw_combat::tools_mob_variants_later::Biome>,
}
/// 炮塔实际命中的伤害通知，不承担再次扣除生命的职责。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TowerHit {
    /// 结算时刻。
    pub at_ms: u64,
    /// 炮塔所在位置。
    pub origin: [Coord; 3],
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
    pub towers: BTreeMap<[Coord; 3], Turret>,
    /// 击倒数，包含外部攻击与炮塔伤害。
    pub kills: u64,
    /// 下一次结算时刻。无活动则休眠。
    pub due_ms: Option<u64>,
    /// 宿主按序号刷怪的累计次数。
    pub spawn_counter: u64,
    /// 宿主最近一次刷怪的时刻（毫秒）。
    pub last_spawn_ms: u64,
    /// 再生只在受击时结算，不再每整秒结算。
    pub regen_on_hit: bool,
    /// 工具与装备后期规则的状态。
    pub later: later::Later,
}
/// 战斗系统本体。单机宿主直接持有它并通过 [`System::command`] 发命令；联机由 [`CombatModule`] 装配。
pub struct CombatSystem {
    seed: u64,
    table: MobTable,
    state: CombatSnapshot,
}
impl CombatSystem {
    /// 以世界种子建立空的战斗系统。
    pub fn new(seed: u64) -> Result<Self, String> {
        let table = MobTable::from_json(MOBS_JSON).map_err(|e| format!("{e:?}"))?;
        Ok(Self {
            seed,
            table,
            state: Default::default(),
        })
    }
    /// 当前战场状态的借用。
    pub fn view(&self) -> &CombatSnapshot {
        &self.state
    }
    /// 内置怪物表的只读借用。
    pub fn mob_table(&self) -> &MobTable {
        &self.table
    }
}
impl CombatSnapshot {
    fn wake(&self) -> Wake {
        self.due_ms.map_or(Wake::Idle, Wake::At)
    }
    fn damage(&mut self, table: &MobTable, id: u64, n: u32, regen: bool) -> (u32, bool) {
        let target = self.enemies.get_mut(&id).expect("索敌结果仍存活");
        let loss = n.min(target.fighter.hp);
        target.fighter.hp -= loss;
        let killed = target.fighter.hp == 0;
        if regen && !killed {
            let f = &mut target.fighter;
            f.hp = f.hp.saturating_add(f.regen_per_s).min(f.max_hp);
        }
        if killed {
            if let Some(e) = self.enemies.remove(&id) {
                self.later.drop_loot(table, id, &e.kind, e.pos);
            }
            self.kills = self.kills.saturating_add(1);
        }
        (loss, killed)
    }
    fn needs_regen(&self) -> bool {
        !self.regen_on_hit
            && self
                .enemies
                .values()
                .any(|e| e.fighter.hp < e.fighter.max_hp && e.fighter.regen_per_s > 0)
    }
}

impl System for CombatSystem {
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
        if (!s.enemies.is_empty() && (!s.towers.is_empty() || s.later.armed())) || s.needs_regen() {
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
                let (damage, killed) = s.damage(&self.table, shot.target, shot.damage, false);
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
        self.tick_later(ctx);
        let s = &mut self.state;
        if !s.regen_on_hit {
            for enemy in s.enemies.values_mut() {
                enemy.fighter.second(0);
            }
        }
        s.due_ms = if s.needs_regen()
            || s.later.firing(!s.enemies.is_empty())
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
    fn version(&self) -> u32 {
        3
    }
    fn save(&self) -> Vec<u8> {
        self.encode()
    }
    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        self.decode(version, bytes)
    }
}
