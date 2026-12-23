//! 战斗状态的存档壳与旧读器。写入只有一种：`u32` 版本 2 加 `mw-mod-combat` 的域字节。
//!
//! 版本 1 是旧单机包的布局，只读不写：敌怪生命、词缀、攻击时刻与刷怪计数。它不含种类与位置，
//! 导入时由宿主按生物编号到生物台账取。见 `docs/design/foundation/combat-migration.md`。

use super::data::MOB_WANDERER_KIND;
use super::driver::{ActorLookup, CombatHost};
use crate::CombatSystem;
use mw_runtime::{Reader, System, Writer};

const CURRENT: u32 = 3;
const LEGACY: u32 = 1;

/// 旧存档里的一只敌怪。词缀沿用旧编号 0–5，与 `adopt` 命令一致。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct LegacyMob {
    pub id: u64,
    pub hp: u32,
    pub max_hp: u32,
    pub regen_per_s: u32,
    pub last_attack_ms: u64,
    pub affixes: Vec<u8>,
}

/// 旧存档全部内容。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct LegacyData {
    pub mobs: Vec<LegacyMob>,
    pub spawn_counter: u64,
    pub last_spawn_ms: u64,
}

/// 读到但尚未装入系统的存档内容。
pub(super) enum Stored {
    Legacy(LegacyData),
    Current(Vec<u8>),
}

/// 存档字节开头的版本号；不足四字节为 `None`。
pub fn version_of(bytes: &[u8]) -> Option<u32> {
    Reader::new(bytes).u32().ok()
}

/// 读档时先核对外壳：未知版本与截断的旧布局在这里报错，不拖到首次装入。
pub fn validate(bytes: &[u8]) -> Result<(), String> {
    decode(bytes).map(|_| ())
}

/// 字节是否已是当前布局（版本 2）。宿主还没装入系统就存档时，当前布局的字节可原样写回。
pub fn is_current_layout(bytes: &[u8]) -> bool {
    version_of(bytes) == Some(CURRENT)
}

/// 写出当前布局。
pub(super) fn encode(sys: &CombatSystem) -> Vec<u8> {
    let mut w = Writer::new();
    w.u32(CURRENT).bytes(&sys.save());
    w.finish()
}

impl CombatHost {
    /// 旧布局导入：台账里没有的编号丢弃（旧包本就如此清理），种类不是敌怪的编号不导入。
    pub(super) fn import_legacy(
        &mut self,
        data: LegacyData,
        now_ms: u64,
        actors: &dyn ActorLookup,
    ) {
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

/// 解出存档壳。
pub(super) fn decode(bytes: &[u8]) -> Result<Stored, String> {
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
    // 条数不设上限，预分配夹紧，损坏的条数读到末尾即报错。
    let mut mobs = Vec::with_capacity(count.min(1024));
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
        let bytes = encode(&sys);
        assert!(is_current_layout(&bytes));
        assert!(!is_current_layout(&legacy_bytes()));
        let Stored::Current(inner) = decode(&bytes).unwrap() else {
            panic!("应读成当前布局");
        };
        let back = CombatSystem::new(5).unwrap().restore(3, &inner).unwrap();
        assert_eq!(back.view(), sys.view());
    }
}
