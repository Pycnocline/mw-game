//! 机器壳方块：编号追加在现有方块之后、旧编号不变、放置物品同名。预期数量由分片目录统计。

use mw_content::shard_blocks::{register_shell_blocks, shell_blocks, ShellLook};
use mw_sandbox::mapping::block_for_item;
use mw_world::{BlockRegistry, Registry};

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
    // 分片目录里 industry-/power- 的方块共 233 个，加洁净车间分组的 6 个、手摇发电机分组的 1 个共 240，其中 8 个机器与熔炉已在旧表中。
    // 后期（-later）分组再加 147 个机器壳方块（工业 79、电力 68），其中 electrolyzer_t1、water_pump_t1 已在旧表中，新登记 145。
    // 再加两个整体模型的整板外观方块（`base:plate_casing`、`base:plate_brick`），只给网格当贴图。
    // 厂房化：加 28 个厂房方块，去掉 4 个旧微型洁净舱控制器。
    // 最后 +5：池式大堆芯的控制器与格架、整机汽轮机组、乏燃料水池与干式贮存场的控制器。
    // 芯片工序 +15：半导体厂 7 台设备，封装厂的终端与 7 台设备。
    assert_eq!(ids.len(), 233 + 6 + 1 - 8 + (147 - 2) + 2 + 28 + 15 - 4 + 5);
    // 有造型的机器另占三个朝向的编号，都接在旧表之后。
    let turned = ids.iter().filter(|id| reg.body(**id).is_some()).count() * 3;
    // 半导体厂 13 台、封装厂 7 台。
    assert_eq!(turned, (12 + 13 + 7) * 3);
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
    let looks: std::collections::BTreeSet<_> =
        shell_blocks().unwrap().iter().map(|s| s.look).collect();
    assert_eq!(looks.len(), 4);
    assert!(looks.contains(&ShellLook::Generator));
    // 露头属于地形，不登记；机器壳不含 world- 与 logistics- 分组。
    assert!(reg.lookup("base:outcrop_uranium").is_none());
}
