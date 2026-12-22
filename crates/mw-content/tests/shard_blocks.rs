//! 机器壳方块：编号追加在现有方块之后、旧编号不变、放置物品同名。应有的方块由机器壳表给出。

use mw_content::shard_blocks::{
    register_shell_blocks, shell_blocks, ShellLook, PLATE_BLOCK, PLATE_BRICK_BLOCK,
};
use mw_sandbox::mapping::block_for_item;
use mw_world::{BlockRegistry, Registry};
use std::collections::BTreeSet;

fn base_registry() -> Registry {
    let mut reg = Registry::new();
    // 代替地形调色板的一个方块，占用前三个纹理槽。
    let mut stone = mw_world::BlockDef::solid("base:stone", 1);
    stone.textures = [1, 1, 2, 3, 1, 1];
    reg.register(stone).unwrap();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    reg
}

#[test]
fn shells_are_appended_after_existing_blocks_without_moving_old_ids() {
    let mut reg = base_registry();
    let before: Vec<String> = (0..reg.len() as u32)
        .map(|i| reg.def(mw_world::BlockId(i)).unwrap().name.clone())
        .collect();
    let ids = register_shell_blocks(&mut reg).unwrap();
    // 机器壳表里旧表没有的每个方块，加两个整体模型的整板外观方块（只给网格当贴图）。
    let mut want: BTreeSet<String> = shell_blocks().unwrap().into_iter().map(|s| s.id).collect();
    want.extend([PLATE_BLOCK, PLATE_BRICK_BLOCK].map(str::to_owned));
    want.retain(|name| !before.contains(name));
    let added: BTreeSet<String> = ids
        .iter()
        .map(|&id| reg.def(id).unwrap().name.clone())
        .collect();
    assert_eq!(added, want);
    assert_eq!(ids.len(), added.len());
    // 有造型的机器另占三个朝向的编号，都接在旧表之后。
    let turned = ids.iter().filter(|id| reg.body(**id).is_some()).count() * 3;
    assert!(turned > 0);
    assert_eq!(reg.len(), before.len() + ids.len() + turned);
    for (i, name) in before.iter().enumerate() {
        assert_eq!(&reg.def(mw_world::BlockId(i as u32)).unwrap().name, name);
    }
    assert_eq!(ids[0].0 as usize, before.len());
    assert!(ids.windows(2).all(|w| w[0] < w[1]));
    // 重复登记不新增，也不报错。
    assert!(register_shell_blocks(&mut reg).unwrap().is_empty());
}

#[test]
fn shell_blocks_are_placeable_by_same_named_items() {
    let mut reg = base_registry();
    register_shell_blocks(&mut reg).unwrap();
    let (items, _) = mw_content::default_items().unwrap();
    for s in shell_blocks().unwrap() {
        assert!(items.id(&s.key).is_some(), "缺放置物品 {}", s.key);
        assert_eq!(block_for_item(&reg, &s.key).as_deref(), Some(s.id.as_str()));
    }
}

#[test]
fn looks_follow_group_and_every_shell_has_its_own_textures() {
    let mut reg = base_registry();
    register_shell_blocks(&mut reg).unwrap();
    let get = |n: &str| reg.def(reg.lookup(n).unwrap()).unwrap().textures;
    // 同一种占位外观的机器也各有贴图槽：共用一组时，资源包给其中一个换贴图会不生效。
    for (a, b) in [
        ("base:crusher_t2", "base:shell_t1"),
        ("base:crusher_t2", "base:lathe_t3"),
        ("base:battery_t2", "base:pump_unit_t2"),
    ] {
        assert!(get(a).iter().all(|slot| !get(b).contains(slot)), "{a} {b}");
    }
    let looks: BTreeSet<_> = shell_blocks().unwrap().iter().map(|s| s.look).collect();
    assert_eq!(looks.len(), 4);
    assert!(looks.contains(&ShellLook::Generator));
    // 露头属于地形，不登记；机器壳不含 world- 与 logistics- 分组。
    assert!(reg.lookup("base:outcrop_uranium").is_none());
}

#[test]
fn a_running_machine_has_a_picture_of_its_own() {
    let mut reg = Registry::new();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_glow_twins(&mut reg).unwrap();
    let faces = |name: &str| reg.def(reg.lookup(name).unwrap()).unwrap().textures;
    let looks = ["", "_ready", "_lit"].map(|s| faces(&format!("base:info_screen{s}")));
    for (i, a) in looks.iter().enumerate() {
        for b in &looks[i + 1..] {
            assert!(a.iter().all(|slot| !b.contains(slot)), "两种外观共用纹理槽");
        }
        // 四周与正面、上下的分法和本名一样。
        for (x, y) in [(0, 1), (0, 5), (2, 3)] {
            assert_eq!(a[x], a[y]);
        }
        assert!(a[0] != a[2] && a[0] != a[4]);
    }
}
