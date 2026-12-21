use glam::IVec3;
use mw_play::VoxelGame;
use mw_player::{FrameInput, Hit};
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn run(g: &mut VoxelGame, frames: usize) {
    for _ in 0..frames {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

fn hit_at(p: BlockPos) -> Option<Hit> {
    Some(Hit {
        cell: IVec3::new(p.x, p.y, p.z),
        normal: IVec3::Y,
        distance: 2.0,
    })
}

fn spot(g: &mut VoxelGame) -> BlockPos {
    run(g, 300);
    let f = g.player().body.pos;
    BlockPos::new(
        f.x.floor() as i32 + 2,
        f.y.floor() as i32 + 3,
        f.z.floor() as i32,
    )
}

#[cfg(feature = "factory")]
#[test]
fn looking_at_a_machine_shows_name_id_source_and_status() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    let at = spot(&mut g);
    assert!(g.look_info(None, false).is_none());
    let press = g.registry().lookup("base:press").unwrap();
    g.set_block(at, press);
    run(&mut g, 5);
    let info = g.look_info(hit_at(at), false).expect("机器有信息");
    assert_eq!(info.lines[0], "冲压机");
    assert_eq!(info.lines[1], "base:press · 来源 base");
    assert!(info.lines[2].starts_with("空闲"), "{:?}", info.lines);
    assert_eq!(info.lines.len(), 3, "不展开只有标题、id 和状态");
    let more = g.look_info(hit_at(at), true).unwrap();
    assert!(more
        .lines
        .iter()
        .any(|l| l.starts_with("挖掘") || l == "瞬间破坏"));
    assert!(more.lines.iter().any(|l| l.starts_with("状态：")));
    assert!(more.lines.iter().any(|l| l.starts_with("累计耗能")));
}

#[test]
fn plain_blocks_show_only_title_and_id_until_expanded() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    let at = spot(&mut g);
    let stone = g.registry().lookup("base:stone").unwrap();
    g.set_block(at, stone);
    let info = g.look_info(hit_at(at), false).unwrap();
    // 简要视图：标题行、标识行，再加石头的采集需求行（需要镐，见 look_harvest）；挖掘与属性行要展开才有。
    assert_eq!(info.lines.len(), 3);
    assert_eq!(info.lines[1], "base:stone · 来源 base");
    assert!(info.lines[2].starts_with("采集："));
    assert!(!info.lines.iter().any(|l| l.starts_with("挖掘")));
    assert!(g.look_info(hit_at(at), true).unwrap().lines.len() > 2);
}

#[test]
fn a_chest_shows_its_fill_and_top_contents_when_expanded() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    let at = spot(&mut g);
    g.set_block(at, g.registry().lookup("base:chest").unwrap());
    run(&mut g, 5);
    let chest = g.chest_at(at).expect("箱子");
    chest
        .write()
        .unwrap()
        .set_slot(0, Some(mw_play::ChestStack::new(mw_items::ItemId(1), 9)));
    let info = g.look_info(hit_at(at), false).unwrap();
    assert!(
        info.lines.iter().any(|l| l.starts_with("容量 1 / ")),
        "{:?}",
        info.lines
    );
    let more = g.look_info(hit_at(at), true).unwrap();
    assert!(
        more.lines.iter().any(|l| l.ends_with("× 9")),
        "{:?}",
        more.lines
    );
}

#[test]
fn other_modules_can_register_extra_lines() {
    use mw_play::LookLine;
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    let at = spot(&mut g);
    g.set_block(at, g.registry().lookup("base:stone").unwrap());
    g.add_look_provider(Box::new(|t| {
        vec![
            LookLine::brief(format!("来自测试：{}", t.id)),
            LookLine::detail("只在展开时显示"),
        ]
    }));
    let info = g.look_info(hit_at(at), false).unwrap();
    assert!(info.lines.contains(&"来自测试：base:stone".to_string()));
    assert!(!info.lines.contains(&"只在展开时显示".to_string()));
    assert!(g
        .look_info(hit_at(at), true)
        .unwrap()
        .lines
        .contains(&"只在展开时显示".to_string()));
}

#[test]
fn a_dropped_item_on_the_ray_is_described() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    spot(&mut g);
    let (items, _) = mw_play::default_items().unwrap();
    let dirt = items.id("dirt").unwrap();
    g.drop_item([0.5, 0.5, 5.5], mw_items::ItemStack::new(dirt, 3), 64, 5.0);
    let eye = [0.5, 0.65, 0.5];
    let info = g
        .look_drop(eye, [0.0, 0.0, 1.0], 6.0, true)
        .expect("射线擦过掉落物");
    assert_eq!(info.lines[1], "base:dirt · 来源 base");
    assert!(
        info.lines.contains(&"数量 3".to_string()),
        "{:?}",
        info.lines
    );
    assert!(g.look_drop(eye, [0.0, 0.0, -1.0], 6.0, false).is_none());
    assert!(g.look_drop(eye, [0.0, 0.0, 1.0], 2.0, false).is_none());
}

#[cfg(feature = "factory")]
#[test]
fn a_machine_lists_its_slots_and_a_tank_names_its_fluid() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    let at = spot(&mut g);
    g.set_block(at, g.registry().lookup("base:press").unwrap());
    run(&mut g, 5);
    let ingot = g.items().id("iron_ingot").unwrap();
    g.industry()
        .unwrap()
        .with_machine(at, |mach| mach.input.insert(ingot.0, 3));
    let more = g.look_info(hit_at(at), true).unwrap();
    assert!(
        more.lines.iter().any(|l| l == "输入槽：铁锭 × 3"),
        "{:?}",
        more.lines
    );
    let icon = g.look_info(hit_at(at), false).unwrap().icon;
    assert!(icon.is_some(), "机器有物品图标");

    let tank_at = BlockPos::new(at.x, at.y, at.z + 3);
    g.set_block(tank_at, g.registry().lookup("base:tank").unwrap());
    run(&mut g, 5);
    let water = g
        .industry()
        .unwrap()
        .fluid_key(1)
        .map(str::to_string)
        .unwrap();
    assert_eq!(water, "water");
    g.tank_at(tank_at)
        .unwrap()
        .write()
        .unwrap()
        .fill(1, 500)
        .unwrap();
    let info = g.look_info(hit_at(tank_at), false).unwrap();
    assert!(
        info.lines
            .iter()
            .any(|l| l.starts_with("水（base:water） 500 /")),
        "{:?}",
        info.lines
    );
}

#[cfg(feature = "factory")]
#[test]
fn look_info_is_read_only_and_keeps_machine_revision() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    let at = spot(&mut g);
    g.set_block(at, g.registry().lookup("base:press").unwrap());
    run(&mut g, 5);
    let before = g
        .production_revision(mw_mod_machine::MACHINE_ID)
        .expect("机器模块修订号");
    let info = g.look_info(hit_at(at), true).expect("机器信息");
    assert_eq!(info.lines[0], "冲压机");
    assert_eq!(
        g.production_revision(mw_mod_machine::MACHINE_ID),
        Some(before),
        "只读准星查询不应增加机器模块修订号"
    );
}
