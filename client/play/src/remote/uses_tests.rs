//! 联机使用类操作：右键门与床、按住右键吃东西、丢出与死亡记录。

use super::tests::remote;
use super::RemoteCmd;
use crate::doors::DoorIds;
use crate::survival::{Mode, Survival};
use crate::EAT_MS;
use glam::IVec3;
use mw_items::{ItemRegistry, ItemStack, PlayerInv};
use mw_player::{FrameInput, UseAction};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos};

fn use_at(p: BlockPos) -> Option<UseAction> {
    Some(UseAction::Use(IVec3::new(p.x, p.y, p.z)))
}

fn catalog() -> ItemRegistry {
    ItemRegistry::from_json(
        r#"{"items":[
            {"key":"bread","name":"面包","category":"other","food":{"satiety":5}},
            {"key":"stone","name":"石头","category":"block"}
        ]}"#,
    )
    .unwrap()
}

#[test]
fn right_click_on_either_half_of_a_door_asks_to_toggle_the_lower_half() {
    let mut game = remote();
    let ids = DoorIds::lookup(&*game.registry).unwrap();
    let lower = BlockPos::new(2, 3, 3);
    let mut chunk = Chunk::default();
    chunk.set(lower.local(), ids.lower_closed);
    chunk.set(lower.offset([0, 1, 0]).local(), ids.upper_closed);
    game.apply_remote_chunk(ChunkPos::new(0, 0, 0), chunk);
    assert!(game.pick_remote_use(use_at(lower.offset([0, 1, 0]))));
    assert!(game.pick_remote_use(use_at(lower)));
    assert_eq!(
        game.remote_use_cmds(),
        [
            RemoteCmd::Door { lower: [2, 3, 3] },
            RemoteCmd::Door { lower: [2, 3, 3] }
        ]
    );
    assert!(game.remote_use_cmds().is_empty(), "取走后清空");
}

#[test]
fn right_click_on_a_bed_asks_to_sleep_and_other_blocks_do_nothing() {
    let mut game = remote();
    let bed = game.registry.lookup(mw_sandbox::bed::BED_BLOCK).unwrap();
    let stone = game.registry.lookup("base:stone").unwrap();
    let at = BlockPos::new(5, 3, 3);
    let mut chunk = Chunk::default();
    chunk.set(at.local(), bed);
    chunk.set(at.offset([1, 0, 0]).local(), stone);
    game.apply_remote_chunk(ChunkPos::new(0, 0, 0), chunk);
    assert!(!game.pick_remote_use(use_at(at.offset([1, 0, 0]))));
    assert!(!game.pick_remote_use(None));
    assert!(game.pick_remote_use(use_at(at)));
    assert_eq!(
        game.remote_use_cmds(),
        [RemoteCmd::Sleep { bed: [5, 3, 3] }]
    );
}

#[test]
fn holding_food_eats_once_per_full_hold_and_never_in_creative() {
    let mut game = remote();
    game.adopt_server_selection(0);
    let items = catalog();
    let bread = items.id("bread").unwrap();
    let mut inv = PlayerInv::new();
    inv.inv.set(0, Some(ItemStack::new(bread, 3)));
    let hold = FrameInput {
        use_held: true,
        ..Default::default()
    };
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    game.tick_remote_eating(&hold, Some(&s), EAT_MS - 1);
    assert!(game.remote_use_cmds().is_empty(), "没按满不吃");
    game.tick_remote_eating(&hold, Some(&s), 1);
    assert_eq!(game.remote_use_cmds(), [RemoteCmd::Eat { slot: 0 }]);
    game.tick_remote_eating(&hold, Some(&s), EAT_MS / 2);
    game.tick_remote_eating(&FrameInput::default(), Some(&s), 1);
    game.tick_remote_eating(&hold, Some(&s), EAT_MS / 2);
    assert!(game.remote_use_cmds().is_empty(), "松手后重新计时");
    s.mode = Mode::Creative;
    game.tick_remote_eating(&hold, Some(&s), EAT_MS);
    assert!(game.remote_use_cmds().is_empty(), "创造模式不吃");
}

#[test]
fn only_food_counts_as_eating() {
    let mut game = remote();
    game.adopt_server_selection(0);
    let items = catalog();
    let mut inv = PlayerInv::new();
    inv.inv
        .set(0, Some(ItemStack::new(items.id("stone").unwrap(), 3)));
    let s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let hold = FrameInput {
        use_held: true,
        ..Default::default()
    };
    game.tick_remote_eating(&hold, Some(&s), EAT_MS * 2);
    assert!(game.remote_use_cmds().is_empty());
}

#[test]
fn death_record_carries_position_and_relic() {
    let mut game = remote();
    game.apply_remote_spawn([2.5, 16., 3.5]);
    let death = game.remote_death(Some([1, 2, 3]), mw_vitals::DamageSource::Lava);
    assert_eq!(death.at, glam::DVec3::new(2.5, 16., 3.5));
    assert_eq!(death.relic, Some(BlockPos::new(1, 2, 3)));
    assert_eq!(
        game.remote_death(None, mw_vitals::DamageSource::Lava).relic,
        None
    );
}

fn hit(cell: [i32; 3], normal: [i32; 3]) -> mw_player::Hit {
    mw_player::Hit {
        cell: IVec3::from_array(cell),
        normal: IVec3::from_array(normal),
        distance: 2.0,
    }
}

#[test]
fn placement_click_is_the_clicked_block_face_and_environment_code() {
    let game = remote();
    let stone = game.registry.lookup("base:stone").unwrap();
    let cam = game.player().camera();
    let at = BlockPos::new(4, 3, 3);
    // 点在 (4,2,3) 的顶面，放进 (4,3,3)。
    let click = game
        .remote_click(at, hit([4, 2, 3], [0, 1, 0]), &cam, Some(stone), stone)
        .unwrap();
    assert_eq!((click.pos, click.face), ([4, 2, 3], 2));
    let ctx = game.placement_ctx(hit([4, 2, 3], [0, 1, 0]), &cam);
    assert_eq!(click.look, ctx.to_code());
    // 点在可替换方块上：放进被点的那一格，点击格取它背面的邻格。
    let inside = game
        .remote_click(at, hit([4, 3, 3], [0, 1, 0]), &cam, Some(stone), stone)
        .unwrap();
    assert_eq!((inside.pos, inside.face), ([4, 2, 3], 2));
    // 放置格与点击不相邻、手里没有方块、变体对不上：退回按名字放置。
    assert!(game
        .remote_click(at, hit([9, 2, 3], [0, 1, 0]), &cam, Some(stone), stone)
        .is_none());
    assert!(game
        .remote_click(at, hit([4, 2, 3], [0, 1, 0]), &cam, None, stone)
        .is_none());
    let sand = game.registry.lookup("base:sand").unwrap();
    assert!(game
        .remote_click(at, hit([4, 2, 3], [0, 1, 0]), &cam, Some(stone), sand)
        .is_none());
}

#[cfg(feature = "factory")]
#[test]
fn using_a_card_only_asks_the_server_to_toggle_its_vacuum() {
    let mut game = remote();
    let at = BlockPos::new(2, 3, 3);
    let ordinary = at.offset([1, 0, 0]);
    let mut chunk = Chunk::default();
    chunk.set(
        at.local(),
        game.registry.lookup(mw_factory_host::VACUUM_BLOCK).unwrap(),
    );
    chunk.set(
        ordinary.local(),
        game.registry.lookup("base:chest").unwrap(),
    );
    game.apply_remote_chunk(at.chunk(), chunk);
    let items = game.chests().items().clone();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv.set(
        0,
        Some(ItemStack::new(items.id("filter_card_snapshot").unwrap(), 1)),
    );
    let s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    assert!(!game.pick_remote_card(use_at(at), None));
    assert!(!game.pick_remote_card(use_at(ordinary), Some(&s)));
    assert!(game.pick_remote_card(use_at(at), Some(&s)));
    assert_eq!(
        game.remote_use_cmds(),
        [RemoteCmd::VacuumCard { pos: [2, 3, 3] }]
    );
    assert!(game
        .set_vacuum_filter(at, Some(vec!["coal".into()]))
        .is_err());
    assert!(game.chest_at(at).is_none());
}

#[cfg(feature = "factory")]
#[test]
fn using_a_cutter_on_a_cable_only_asks_the_server() {
    let mut game = remote();
    let at = BlockPos::new(2, 3, 3);
    let mut chunk = Chunk::default();
    chunk.set(
        at.local(),
        game.registry.lookup("base:cable_t0").expect("电缆方块"),
    );
    game.apply_remote_chunk(at.chunk(), chunk);
    let items = game.chests().items().clone();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let cutter = items.id("cable_cutter").unwrap();
    inv.inv.set(0, Some(ItemStack::new(cutter, 1)));
    let s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let hit = Some(mw_player::Hit {
        cell: IVec3::new(2, 3, 3),
        normal: IVec3::Y,
        distance: 1.0,
    });
    assert!(!game.pick_remote_tool(false, hit, Some(&s)));
    assert!(game.pick_remote_tool(true, hit, Some(&s)));
    assert_eq!(
        game.remote_use_cmds(),
        [RemoteCmd::ToolUse { pos: [2, 3, 3] }]
    );
    assert_eq!(game.block(at), game.registry.lookup("base:cable_t0"));
}

#[test]
#[cfg(feature = "factory")]
fn right_click_on_a_state_block_asks_the_server_and_changes_nothing_locally() {
    let mut game = remote();
    let gate = game.registry.lookup("base:door_wood").unwrap();
    let at = BlockPos::new(4, 3, 3);
    let mut chunk = Chunk::default();
    chunk.set(at.local(), gate);
    game.apply_remote_chunk(ChunkPos::new(0, 0, 0), chunk);
    assert!(game.pick_remote_use(use_at(at)));
    assert_eq!(
        game.remote_use_cmds(),
        [RemoteCmd::Interact { pos: [4, 3, 3] }]
    );
    assert_eq!(game.block(at), Some(gate), "不预测开合");
}

#[test]
fn a_chip_asks_the_server_only_for_what_would_work() {
    use mw_circuit::ChipSource;
    let mut game = remote();
    let mut chunk = Chunk::default();
    let at = |x: i32| BlockPos::new(x, 3, 3);
    for (x, name) in [
        (1, "signal_pin:west"),
        (2, "signal_inverter:west"),
        (3, "signal_pin:west"),
        (5, "signal_chip"),
        (7, "signal_chip_on"),
    ] {
        let id = game.registry.lookup(&format!("base:{name}")).unwrap();
        chunk.set(at(x).local(), id);
    }
    game.apply_remote_chunk(ChunkPos::new(0, 0, 0), chunk);
    let mut notes = Vec::new();
    let mut click = |game: &mut crate::VoxelGame, x| {
        assert!(game.pick_remote_chip(at(x), &mut notes));
        game.remote_use_cmds()
    };
    let ask = |from| RemoteCmd::Chip {
        pos: [5, 3, 3],
        from,
    };
    assert_eq!(click(&mut game, 5), [], "没选框也没拷贝，只提示");
    // 没有朝外引脚的框不发给服务端。
    game.build.select(at(2), at(2));
    assert_eq!(click(&mut game, 5), []);
    game.build.select(at(3), at(1));
    let area = ChipSource::Area([3, 3, 3], [1, 3, 3]);
    assert_eq!(click(&mut game, 5), [ask(area)]);
    assert_eq!(click(&mut game, 7), [], "记住这片");
    assert_eq!(click(&mut game, 5), [ask(ChipSource::Copy([7, 3, 3]))]);
    assert_eq!(notes.len(), 5);
    assert!(!game.pick_remote_chip(at(1), &mut notes));
}
