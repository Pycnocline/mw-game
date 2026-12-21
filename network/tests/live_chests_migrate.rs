//! 旧版 `chests` 存档（v1、v2）启动时迁成 v3，随下次存档写回；v3 原样读取，损坏仍拒绝开服。
//! 旧字节按设计文档第 2 节手写，期望的物品键按冻结表前缀（前 12 项）手推，不取自被测实现。

use anyhow::Result;
use mw_network::authority::{AuthorityConfig, AuthorityService};
use mw_save::DirStore;

#[allow(dead_code)]
mod support;
use support::chests::{held, make_save_raw, seeded, stored, CHEST};
use support::make_grants;

/// `[3, 1, 0]` 处的箱子：槽 0 为编号 4（cobble）×8，槽 1 为编号 5（sand）×4，槽 2 为编号 3（stone）×200。
const SLOTS: [(u32, u32); 3] = [(4, 8), (5, 4), (3, 200)];

fn old(version: u8, count: usize) -> Vec<u8> {
    let mut out = vec![version];
    out.extend(1u32.to_le_bytes());
    CHEST.iter().for_each(|v| out.extend(v.to_le_bytes()));
    let mut cells = SLOTS.to_vec();
    if version == 2 {
        out.extend((count as u32).to_le_bytes());
        cells.truncate(count);
    } else {
        cells.resize(27, (0, 0));
    }
    for (id, n) in cells {
        out.extend(id.to_le_bytes());
        out.extend(n.to_le_bytes());
    }
    out
}

fn open(dir: &std::path::Path) -> Result<std::sync::Arc<AuthorityService>> {
    AuthorityService::open(AuthorityConfig::new(dir, make_grants()?))
}

fn disk(dir: &std::path::Path, blocks: &mw_world::Registry) -> Result<Vec<u8>> {
    let mut store = DirStore::open_readonly(dir, blocks)?;
    Ok(
        mw_save::paged_entries::read_records(&mut store, "chests", &mut Default::default())?
            .expect("chests domain"),
    )
}

#[test]
fn v1_and_v2_are_migrated_at_start_and_written_back_as_v3_on_the_next_save() -> Result<()> {
    for (version, count) in [(1u8, 27usize), (2, 3)] {
        let home = tempfile::tempdir()?;
        let dir = home.path().join("save");
        let blocks = make_save_raw(&dir, Some(&old(version, count)), &[])?;
        assert_eq!(disk(&dir, &blocks)?[0], version);
        let auth = open(&dir)?;
        // 启动本身不改盘；下次存档才写回。
        assert_eq!(disk(&dir, &blocks)?[0], version, "v{version} 启动不写盘");
        auth.save_at_boundary(&dir)?;
        assert_eq!(disk(&dir, &blocks)?[0], 4, "v{version} 写回为当前的 v4");
        let all = stored(&dir, &blocks)?;
        assert_eq!(held(&all, CHEST, "cobble"), Some(8));
        assert_eq!(held(&all, CHEST, "sand"), Some(4));
        assert_eq!(
            held(&all, CHEST, "stone"),
            Some(200),
            "超堆叠上限按原数保留"
        );
        // 再开一次：已是 v3，字节不再变化。
        let written = disk(&dir, &blocks)?;
        drop(auth);
        open(&dir)?.save_at_boundary(&dir)?;
        assert_eq!(disk(&dir, &blocks)?, written);
    }
    Ok(())
}

#[test]
fn v3_is_read_as_is_and_a_clean_start_does_not_rewrite_it() -> Result<()> {
    let home = tempfile::tempdir()?;
    let dir = home.path().join("save");
    let blocks = make_save_raw(&dir, Some(&seeded().encode().unwrap()), &[])?;
    let before = disk(&dir, &blocks)?;
    open(&dir)?.save_at_boundary(&dir)?;
    assert_eq!(disk(&dir, &blocks)?, before);
    assert_eq!(held(&stored(&dir, &blocks)?, CHEST, "cobble"), Some(8));
    Ok(())
}

#[test]
fn corrupt_or_unmappable_chest_domains_refuse_to_start() -> Result<()> {
    let good1 = old(1, 27);
    let mut trailing = old(2, 3);
    trailing.push(0);
    let mut unknown = old(2, 3);
    unknown[0] = 9;
    let beyond_prefix = {
        // 编号 12 需要世界配置记录才能还原，这里没有记录。
        let mut v = old(2, 3);
        // 头 5 字节、坐标 12 字节、格数 4 字节之后是第一个槽：编号 12、数量 1。
        v[21..25].copy_from_slice(&12u32.to_le_bytes());
        v[25..29].copy_from_slice(&1u32.to_le_bytes());
        v
    };
    let cases: [(&str, Vec<u8>); 5] = [
        ("截断的 v1", good1[..good1.len() - 3].to_vec()),
        ("v2 尾部多余", trailing),
        ("未知版本", unknown),
        ("前缀外编号且缺配置记录", beyond_prefix),
        ("只有版本字节", vec![2]),
    ];
    for (name, bytes) in cases {
        let home = tempfile::tempdir()?;
        let dir = home.path().join("save");
        make_save_raw(&dir, Some(&bytes), &[])?;
        let err = open(&dir)
            .err()
            .unwrap_or_else(|| panic!("{name} 应拒绝开服"));
        assert!(err.to_string().contains("chests"), "{name}：{err}");
        if name.starts_with("前缀外") {
            assert!(err.to_string().contains("profile"), "{err}");
        }
    }
    Ok(())
}
