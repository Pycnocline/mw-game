//! 战斗状态的轻量小端编解码：敌怪生命值、精英词缀与刷怪计数。

use mw_combat::{Affix, Elite, Fighter};
use mw_runtime::{Reader, Writer};
use std::collections::BTreeMap;

const SAVE_VERSION: u32 = 1;
const MAX_MOBS: usize = 50_000;

/// 单只敌对生物的运行期战斗状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MobState {
    pub fighter: Fighter,
    pub elite: Option<Elite>,
    pub last_attack_ms: u64,
}

pub(crate) struct CombatSaveData {
    pub mobs: BTreeMap<u64, MobState>,
    pub spawn_counter: u64,
    pub last_spawn_ms: u64,
}

fn affix_code(a: Affix) -> u8 {
    match a {
        Affix::Sturdy => 0,
        Affix::Swift => 1,
        Affix::Heavy => 2,
        Affix::Regen => 3,
        Affix::Guard => 4,
        Affix::Fireproof => 5,
    }
}

fn decode_affix(v: u8) -> Result<Affix, String> {
    Ok(match v {
        0 => Affix::Sturdy,
        1 => Affix::Swift,
        2 => Affix::Heavy,
        3 => Affix::Regen,
        4 => Affix::Guard,
        5 => Affix::Fireproof,
        _ => return Err(format!("未知精英词缀编号 {v}")),
    })
}

pub(crate) fn encode_combat(data: &CombatSaveData) -> Vec<u8> {
    let mut w = Writer::new();
    w.u32(SAVE_VERSION)
        .u64(data.spawn_counter)
        .u64(data.last_spawn_ms)
        .u32(data.mobs.len() as u32);
    for (&id, mob) in &data.mobs {
        w.u64(id)
            .u32(mob.fighter.hp)
            .u32(mob.fighter.max_hp)
            .u32(mob.fighter.regen_per_s)
            .u64(mob.last_attack_ms);
        match &mob.elite {
            Some(elite) => {
                w.u8(1).u8(elite.affixes.len() as u8);
                for &a in &elite.affixes {
                    w.u8(affix_code(a));
                }
            }
            None => {
                w.u8(0);
            }
        }
    }
    w.finish()
}

pub(crate) fn decode_combat(bytes: &[u8]) -> Result<CombatSaveData, String> {
    let mut r = Reader::new(bytes);
    let version = r.u32()?;
    if version != SAVE_VERSION {
        return Err(format!("不支持的战斗状态存档版本 {version}"));
    }
    let spawn_counter = r.u64()?;
    let last_spawn_ms = r.u64()?;
    let count = r.u32()? as usize;
    if count > MAX_MOBS {
        return Err(format!("敌怪数量越界 {count}"));
    }
    let mut mobs = BTreeMap::new();
    for _ in 0..count {
        let id = r.u64()?;
        let fighter = Fighter {
            hp: r.u32()?,
            max_hp: r.u32()?,
            regen_per_s: r.u32()?,
        };
        let last_attack_ms = r.u64()?;
        let elite = match r.u8()? {
            0 => None,
            1 => {
                let n = r.u8()? as usize;
                let mut affixes = Vec::with_capacity(n);
                for _ in 0..n {
                    affixes.push(decode_affix(r.u8()?)?);
                }
                Some(Elite { affixes })
            }
            v => return Err(format!("非法精英标志 {v}")),
        };
        mobs.insert(
            id,
            MobState {
                fighter,
                elite,
                last_attack_ms,
            },
        );
    }
    Ok(CombatSaveData {
        mobs,
        spawn_counter,
        last_spawn_ms,
    })
}
