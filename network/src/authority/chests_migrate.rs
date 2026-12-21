//! 旧版 `chests` v1、v2 迁成 v3：读数字槽，经冻结表还原成稳定物品键，再用 v3 编码写出。
//!
//! 字节约定（整数均为小端，见 `docs/design/foundation/container-item-data.md` 第 2 节）：
//! 头 `版本 u8、记录数 u32`；每条记录先写三个 `i32` 坐标。v1 固定 27 格，v2 随后先写格数 `u32`
//! （1 至 1024）。每个旧槽是 `编号 u32、数量 u32`，数量为 0 即空槽，空槽的编号不查。
//! 旧箱允许单格超出堆叠上限，按原数导入，不截断。未知版本、重复坐标、编号无法还原、
//! 截断与多余字节都整体报错，调用方据此拒绝开服。

use super::chests_legacy::Legacy;
use mw_items::{ItemRegistry, ItemStack};
use mw_mod_containers::{Chest, Containers, CHEST_SLOTS, MAX_SLOTS};
use mw_save::WorldMeta;
use std::collections::BTreeSet;
use std::sync::Arc;

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn word(&mut self) -> Result<u32, String> {
        let (head, rest) = self.0.split_first_chunk::<4>().ok_or("存档被截断")?;
        self.0 = rest;
        Ok(u32::from_le_bytes(*head))
    }
}

/// 是否旧版编码（首字节为 1 或 2）。
pub(super) fn is_legacy(bytes: &[u8]) -> bool {
    matches!(bytes.first(), Some(1 | 2))
}

/// 把 v1 或 v2 字节迁成 v3 字节。`meta` 是存盘原样的世界元数据。
pub(super) fn to_v3(
    bytes: &[u8],
    meta: &WorldMeta,
    items: &Arc<ItemRegistry>,
) -> Result<Vec<u8>, String> {
    let version = *bytes.first().ok_or("存档为空")?;
    if !matches!(version, 1 | 2) {
        return Err(format!("不是旧版编码：版本 {version}"));
    }
    let mut r = Reader(&bytes[1..]);
    let mut legacy = Legacy::new(meta);
    let mut all = Containers::new(items.clone());
    let mut seen = BTreeSet::new();
    for _ in 0..r.word()? {
        let pos = [r.word()? as i32, r.word()? as i32, r.word()? as i32];
        let slots = if version == 1 {
            CHEST_SLOTS as u32
        } else {
            r.word()?
        };
        if !seen.insert(pos) {
            return Err(format!("重复位置 {pos:?}"));
        }
        if !(1..=MAX_SLOTS).contains(&slots) || slots as usize > r.0.len() / 8 {
            return Err(format!("{pos:?} 格数不合理或数据被截断"));
        }
        let mut cells = Vec::with_capacity(slots as usize);
        for i in 0..slots {
            let (id, count) = (r.word()?, r.word()?);
            cells.push(if count == 0 {
                None
            } else {
                let item = legacy
                    .resolve(id, items)
                    .map_err(|e| format!("{pos:?} 槽 {i} 旧编号 {id}：{e}"))?;
                Some(ItemStack::new(item, count))
            });
        }
        all.insert(pos, Chest::from_slots(cells, items.clone()));
    }
    if !r.0.is_empty() {
        return Err("存档尾部有多余字节".into());
    }
    all.encode()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::chests::{ChestHost, CHESTS_REV_STATE, CHESTS_STATE};
    use mw_runtime::profile::{WorldProfile, RECORD_KEY};
    use mw_runtime::MemoryStore;
    use mw_save::StateStore;

    const AT: [i32; 3] = [1, -2, 3];
    /// 一个旧箱：坐标与 `(编号, 数量)` 槽。
    type Boxed<'a> = ([i32; 3], &'a [(u32, u32)]);

    fn items() -> Arc<ItemRegistry> {
        Arc::new(mw_sandbox::builtin().unwrap().0)
    }

    /// 按设计文档第 2 节手写旧编码：`(编号, 数量)` 槽，v1 不带格数，v2 带。
    fn old(version: u8, boxes: &[Boxed<'_>]) -> Vec<u8> {
        let mut out = vec![version];
        out.extend((boxes.len() as u32).to_le_bytes());
        for (pos, slots) in boxes {
            pos.iter().for_each(|v| out.extend(v.to_le_bytes()));
            if version == 2 {
                out.extend((slots.len() as u32).to_le_bytes());
            }
            for (id, n) in *slots {
                out.extend(id.to_le_bytes());
                out.extend(n.to_le_bytes());
            }
        }
        out
    }

    /// 27 格，只填 `filled` 里给的格。
    fn full(filled: &[(usize, u32, u32)]) -> Vec<(u32, u32)> {
        let mut cells = vec![(0, 0); CHEST_SLOTS];
        for &(i, id, n) in filled {
            cells[i] = (id, n);
        }
        cells
    }

    fn meta(profile: Option<&str>) -> WorldMeta {
        let mut meta = WorldMeta {
            names: mw_world::NameTable::from_names(vec!["base:air".into(), "base:chest".into()]),
            ..WorldMeta::default()
        };
        if let Some(text) = profile {
            meta.records.insert(RECORD_KEY.into(), text.into());
        }
        meta
    }

    /// 迁移后各格的 (物品名, 数量)，用设计表里手推的键核对。
    fn keys(bytes: &[u8]) -> Vec<Option<(String, u32)>> {
        let reg = items();
        let all = Containers::decode(bytes, reg.clone()).unwrap();
        let chest = all.get(AT).unwrap();
        chest
            .slots()
            .iter()
            .map(|s| s.map(|s| (reg.get(s.item).key.to_string(), s.count)))
            .collect()
    }

    #[test]
    fn v1_prefix_ids_map_by_the_frozen_order_and_empty_slots_ignore_their_id() {
        // 前 12 项：log plank stick stone cobble sand coal copper_ore iron_ore copper_ingot iron_ingot gear。
        let cells = full(&[(0, 4, 8), (1, 5, 4), (2, 11, 1)]);
        let mut cells = cells;
        cells[3] = (999_999, 0);
        let v3 = to_v3(&old(1, &[(AT, &cells)]), &meta(None), &items()).unwrap();
        assert_eq!(v3[0], 4, "箱子存档已升到 v4，迁移结果直接是当前版本");
        let got = keys(&v3);
        assert_eq!(got.len(), CHEST_SLOTS);
        assert_eq!(got[0], Some(("cobble".into(), 8)));
        assert_eq!(got[1], Some(("sand".into(), 4)));
        assert_eq!(got[2], Some(("gear".into(), 1)));
        assert!(got[3..].iter().all(Option::is_none));
    }

    #[test]
    fn v2_keeps_its_slot_count_and_over_stack_counts_survive_the_trip() {
        let v2 = old(2, &[(AT, &[(4, 200), (0, 0), (3, 1)])]);
        let v3 = to_v3(&v2, &meta(None), &items()).unwrap();
        let got = keys(&v3);
        assert_eq!(got.len(), 3);
        assert_eq!(
            got[0],
            Some(("cobble".into(), 200)),
            "超出堆叠上限也按原数导入"
        );
        assert_eq!(got[1], None);
        assert_eq!(got[2], Some(("stone".into(), 1)));
    }

    #[test]
    fn ids_past_the_prefix_follow_the_recorded_pack_set() {
        // 编号 12：纯底座是 glass（`base glass …` 行首项），带工厂包则是 wire（`factory wire …` 先于它）。
        let one = old(2, &[(AT, &[(12, 1)])]);
        let base = WorldProfile::stable().encode();
        assert_eq!(
            base,
            format!("{} sim=stable packs=", WorldProfile::stable().id)
        );
        let got = keys(&to_v3(&one, &meta(Some(&base)), &items()).unwrap());
        assert_eq!(got[0], Some(("glass".into(), 1)));
        // 带工厂包时编号 12 是 wire。本测试用的服务端物品表只有底座，没有 wire：按“当前表缺项”拒绝，
        // 而不是误还原成 glass；错误里点名 wire 说明历史表按记录选对了。
        let factory = meta(Some("base:stable sim=stable packs=factory"));
        let err = to_v3(&one, &factory, &items()).unwrap_err();
        assert!(err.contains("缺少物品 wire"), "{err}");
        // 没有配置记录无法确定原表：拒绝，且提示位置与编号。
        let err = to_v3(&one, &meta(None), &items()).unwrap_err();
        assert!(
            err.contains("[1, -2, 3]") && err.contains("12") && err.contains("profile"),
            "{err}"
        );
    }

    #[test]
    fn malformed_old_domains_are_refused() {
        let good = old(1, &[(AT, &full(&[(0, 4, 8)]))]);
        let reg = items();
        let m = meta(None);
        assert!(to_v3(&good[..good.len() - 1], &m, &reg).is_err(), "截断");
        let mut extra = good.clone();
        extra.push(0);
        assert!(to_v3(&extra, &m, &reg).is_err(), "多余字节");
        let dup = old(2, &[(AT, &[(4, 1)]), (AT, &[(4, 2)])]);
        assert!(to_v3(&dup, &m, &reg).unwrap_err().contains("重复"));
        let no_cells = old(2, &[(AT, &[])]);
        assert!(to_v3(&no_cells, &m, &reg).is_err(), "零格");
        let mut huge = old(2, &[(AT, &[(4, 1)])]);
        huge[17..21].copy_from_slice(&5000u32.to_le_bytes());
        assert!(to_v3(&huge, &m, &reg).is_err(), "格数超过剩余字节");
        let profile = WorldProfile::stable().encode();
        let beyond = old(2, &[(AT, &[(5000, 1)])]);
        assert!(
            to_v3(&beyond, &meta(Some(&profile)), &reg).is_err(),
            "编号越界"
        );
        let mut v9 = good;
        v9[0] = 9;
        assert!(to_v3(&v9, &m, &reg).is_err());
    }

    #[test]
    fn host_loads_old_domains_marks_them_dirty_and_writes_v3_once() {
        for old_bytes in [
            old(1, &[(AT, &full(&[(0, 4, 8)]))]),
            old(2, &[(AT, &[(4, 8)])]),
        ] {
            let mut store = MemoryStore::default();
            store.write_state(CHESTS_STATE, &old_bytes).unwrap();
            let mut host = ChestHost::load(&mut store, items(), &meta(None)).unwrap();
            assert_eq!(host.rev(), 0, "迁移不改域修订");
            let rev = host.stage_save(&mut store).unwrap();
            assert_eq!(rev, Some(0), "内容没变也要写回");
            let disk = store.read_state(CHESTS_STATE).unwrap().unwrap();
            assert_eq!(disk[0], 4);
            assert_eq!(keys(&disk)[0], Some(("cobble".into(), 8)));
            assert_eq!(
                store.read_state(CHESTS_REV_STATE).unwrap().unwrap(),
                0u64.to_le_bytes()
            );
            host.mark_saved(0);
            assert!(host.stage_save(&mut store).unwrap().is_none(), "只写一次");
            // 写回后再读：已是 v3，不再迁移也不脏。
            let back = ChestHost::load(&mut store, items(), &meta(None)).unwrap();
            assert!(back.clone_clean());
        }
    }

    #[test]
    fn host_refuses_a_broken_old_domain_without_touching_it() {
        let mut store = MemoryStore::default();
        let bad = old(1, &[(AT, &full(&[(0, 4, 8)]))]);
        store.write_state(CHESTS_STATE, &bad[..20]).unwrap();
        let err = ChestHost::load(&mut store, items(), &meta(None))
            .err()
            .unwrap();
        assert!(err.to_string().contains("无法迁移"), "{err}");
        assert_eq!(store.read_state(CHESTS_STATE).unwrap().unwrap(), &bad[..20]);
    }
}
