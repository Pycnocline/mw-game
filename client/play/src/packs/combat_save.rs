//! 战斗状态的存档壳与旧读器。写入只有一种：`u32` 版本 2 加 `mw-mod-combat` 的域字节。
//!
//! 版本 1 是旧单机包的布局，只读不写：敌怪生命、词缀、攻击时刻与刷怪计数。它不含种类与位置，
//! 导入时由宿主按生物编号到生物台账取。见 `docs/design/foundation/combat-migration.md`。

use mw_mod_combat::CombatSystem;
use mw_runtime::{Reader, System, Writer};

const CURRENT: u32 = 2;
const LEGACY: u32 = 1;
const MAX_MOBS: usize = 50_000;

/// 旧存档里的一只敌怪。词缀沿用旧编号 0–5，与 `adopt` 命令一致。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LegacyMob {
    pub id: u64,
    pub hp: u32,
    pub max_hp: u32,
    pub regen_per_s: u32,
    pub last_attack_ms: u64,
    pub affixes: Vec<u8>,
}

/// 旧存档全部内容。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LegacyData {
    pub mobs: Vec<LegacyMob>,
    pub spawn_counter: u64,
    pub last_spawn_ms: u64,
}

/// 读到但尚未装入系统的存档内容。
pub(crate) enum Stored {
    Legacy(LegacyData),
    Current(Vec<u8>),
}

/// 写出当前布局。
pub(crate) fn encode(sys: &CombatSystem) -> Vec<u8> {
    let mut w = Writer::new();
    w.u32(CURRENT).bytes(&sys.save());
    w.finish()
}

/// 把待装入的内容原样写回，用于还没来得及装入就存档的情形。
pub(crate) fn encode_stored(stored: &Stored) -> Option<Vec<u8>> {
    match stored {
        Stored::Current(bytes) => {
            let mut w = Writer::new();
            w.u32(CURRENT).bytes(bytes);
            Some(w.finish())
        }
        Stored::Legacy(_) => None,
    }
}

/// 解出存档壳。
pub(crate) fn decode(bytes: &[u8]) -> Result<Stored, String> {
    let mut r = Reader::new(bytes);
    match r.u32()? {
        CURRENT => Ok(Stored::Current(r.bytes()?.to_vec())),
        LEGACY => decode_legacy(&mut r).map(Stored::Legacy),
        v => Err(format!("不支持的战斗状态存档版本 {v}")),
    }
}

fn decode_legacy(r: &mut Reader<'_>) -> Result<LegacyData, String> {
    let spawn_counter = r.u64()?;
    let last_spawn_ms = r.u64()?;
    let count = r.u32()? as usize;
    if count > MAX_MOBS {
        return Err(format!("敌怪数量越界 {count}"));
    }
    let mut mobs = Vec::with_capacity(count);
    for _ in 0..count {
        let (id, hp, max_hp, regen_per_s) = (r.u64()?, r.u32()?, r.u32()?, r.u32()?);
        let last_attack_ms = r.u64()?;
        let affixes = match r.u8()? {
            0 => Vec::new(),
            1 => {
                let n = r.u8()?;
                let mut v = Vec::with_capacity(n.into());
                for _ in 0..n {
                    let code = r.u8()?;
                    if code > 5 {
                        return Err(format!("未知精英词缀编号 {code}"));
                    }
                    v.push(code);
                }
                v
            }
            v => return Err(format!("非法精英标志 {v}")),
        };
        mobs.push(LegacyMob {
            id,
            hp,
            max_hp,
            regen_per_s,
            last_attack_ms,
            affixes,
        });
    }
    Ok(LegacyData {
        mobs,
        spawn_counter,
        last_spawn_ms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 手工按旧布局拼一份字节，期望值不经任何编码器。
    fn legacy_bytes() -> Vec<u8> {
        let mut w = Writer::new();
        w.u32(1).u64(7).u64(35_000).u32(2);
        w.u64(11).u32(4).u32(10).u32(0).u64(900).u8(0);
        w.u64(12)
            .u32(9)
            .u32(20)
            .u32(1)
            .u64(0)
            .u8(1)
            .u8(2)
            .u8(0)
            .u8(3);
        w.finish()
    }

    #[test]
    fn reads_the_old_layout_field_by_field() {
        let Stored::Legacy(d) = decode(&legacy_bytes()).unwrap() else {
            panic!("应读成旧布局");
        };
        assert_eq!((d.spawn_counter, d.last_spawn_ms), (7, 35_000));
        assert_eq!(d.mobs.len(), 2);
        assert_eq!(
            d.mobs[0],
            LegacyMob {
                id: 11,
                hp: 4,
                max_hp: 10,
                regen_per_s: 0,
                last_attack_ms: 900,
                affixes: vec![]
            }
        );
        assert_eq!(d.mobs[1].affixes, vec![0, 3]);
        assert_eq!(d.mobs[1].regen_per_s, 1);
    }

    #[test]
    fn rejects_unknown_versions_bad_flags_and_truncation() {
        let mut w = Writer::new();
        w.u32(9);
        assert!(decode(&w.finish()).is_err());
        let mut bad = legacy_bytes();
        let n = bad.len();
        bad[n - 1] = 9; // 最后一个词缀编号
        assert!(decode(&bad).is_err());
        assert!(decode(&legacy_bytes()[..30]).is_err());
    }

    #[test]
    fn current_layout_round_trips_through_the_module() {
        let mut sys = CombatSystem::new(5).unwrap();
        sys.command(0, b"adopt 1 base:mob_wanderer 1 0 0 6 10 40 -")
            .unwrap();
        let Stored::Current(inner) = decode(&encode(&sys)).unwrap() else {
            panic!("应读成当前布局");
        };
        let back = CombatSystem::new(5).unwrap().restore(2, &inner).unwrap();
        assert_eq!(back.view(), sys.view());
        assert_eq!(
            encode_stored(&Stored::Current(inner)).unwrap(),
            encode(&sys)
        );
    }
}
