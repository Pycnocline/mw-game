//! 箱、炉、遗物箱使用同一件带数据物品，实际保存、关局、重开并取回。
#[allow(dead_code)]
mod common;
use mw_items::{ItemData, ItemRegistry, ItemStack, PlayerInv, TOOL_WEAR_KEY};
use mw_play::{Chest, DamageSource, Furnace, Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry, AIR};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn tagged(items: &ItemRegistry, key: &str, n: u32) -> ItemStack {
    items.with_entry(
        ItemStack::new(items.id(key).unwrap(), 1),
        TOOL_WEAR_KEY,
        Some(n.to_le_bytes().to_vec()),
    )
}
fn assert_wear(items: &ItemRegistry, s: ItemStack, n: u32) {
    assert_eq!(s.count, 1);
    assert_eq!(items.entry(s, TOOL_WEAR_KEY).unwrap(), n.to_le_bytes());
}

#[test]
fn data_is_interned_by_value_and_ordinary_transport_skips_it() {
    let (items, _) = mw_play::default_items().unwrap();
    let items = Arc::new(items);
    let mut chest = Chest::new(5, items.clone());
    let s = tagged(&items, "stone", 7);
    let a = items.with_entry(s, "other", Some(vec![]));
    let mut data = ItemData::new();
    data.insert("other".into(), vec![]);
    data.insert(TOOL_WEAR_KEY.into(), 7u32.to_le_bytes().to_vec());
    let id = items.intern_data(data);
    assert!(id.is_some());
    assert_eq!(id, a.data);
    assert!(a.same_kind(&ItemStack { data: id, ..s }));
    assert_eq!(items.intern_data(ItemData::new()), None);
    let b = tagged(&items, "stone", 8);
    assert_ne!(s.data, b.data);
    for stack in [s, b, s, a] {
        assert_eq!(chest.give(stack), 1);
    }
    assert_eq!(
        chest.slots()[..3],
        [Some(s.with_count(2)), Some(b), Some(a)]
    );
    assert_eq!(chest.peek(&|_| true), None);
    assert_eq!(chest.take(64, &|_| true), None);
    let plain = ItemStack::new(s.item, 5);
    assert_eq!(chest.give(plain), 5);
    assert_eq!(chest.peek(&|_| true), Some(plain));
    assert_eq!(chest.take(3, &|_| true), Some(plain.with_count(3)));
    assert_eq!(chest.slots()[0], Some(s.with_count(2)));
    let tool = tagged(&items, "wooden_pick", 12);
    assert_eq!(chest.give(tool.with_count(3)), 1);
}

#[test]
fn data_fuel_inputs_and_incompatible_outputs_never_burn_or_merge() {
    let (items, recipes) = mw_play::default_items().unwrap();
    let ore = ItemStack::new(items.id("copper_ore").unwrap(), 1);
    let fuel = ItemStack::new(items.id("coal").unwrap(), 1);
    for (slot, key) in [(0, "copper_ore"), (2, "coal"), (3, "copper_ingot")] {
        let mut f = Furnace {
            inputs: [Some(ore), None],
            fuel: Some(fuel),
            ..Default::default()
        };
        f.set_slot(slot, Some(tagged(&items, key, 7)), 64);
        let before = f.clone();
        f.step(&items, &recipes, 30000);
        assert_eq!(f, before);
    }
    let mut f = Furnace {
        inputs: [Some(ore), None],
        fuel: Some(fuel),
        ..Default::default()
    };
    f.step(&items, &recipes, 2999);
    f.output = Some(tagged(&items, "copper_ingot", 10));
    let heat = f.fuel_left_ms;
    f.step(&items, &recipes, 1);
    assert_eq!(f.fuel_left_ms, heat - 1);
    assert_eq!(f.inputs[0], Some(ore));
    assert_wear(&items, f.output.take().unwrap(), 10);
    f.step(&items, &recipes, 1);
    assert!(f.inputs[0].is_none());
    assert_eq!(f.output.unwrap().data, None);
}

struct Save(PathBuf);
impl Drop for Save {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
impl Save {
    fn new(name: &str) -> Self {
        Self(std::env::temp_dir().join(format!("mw-data-{name}-{}", std::process::id())))
    }
    fn open(&self) -> (VoxelGame, BlockPos) {
        let mut game = VoxelGame::open(Some(self.0.clone()), 7, common::cfg()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            game.frame(&FrameInput::default(), 0.016);
            let at = common::pump_pos(&game).offset([1, 1, 0]);
            if game.player().body.on_ground
                && game.block(at).is_some()
                && game.block(at.offset([1, 0, 0])).is_some()
            {
                return (game, at);
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

#[test]
fn data_only_death_chest_and_all_four_furnace_slots_survive_reload() {
    let dir = Save::new("reload");
    let (chest, furnace, relic) = {
        let (mut game, at) = dir.open();
        let (items, _) = game.shared_catalog();
        tagged(&items, "stone", 999);
        let a = tagged(&items, "wooden_pick", 7);
        let b = tagged(&items, "wooden_pick", 8);
        let f = at.offset([1, 0, 0]);
        game.set_block(at, game.registry().lookup("base:chest").unwrap())
            .unwrap();
        game.set_block(f, game.registry().lookup("base:furnace").unwrap())
            .unwrap();
        let c = game.chest_at(at).unwrap();
        let extra = items.with_entry(a, "unknown", Some(vec![0, 255, 0]));
        for stack in [extra, b] {
            assert_eq!(c.write().unwrap().give(stack), 1);
        }
        let shared = game.furnace_at(f).unwrap();
        for i in 0..4 {
            shared.write().unwrap().set_slot(
                i,
                Some(tagged(&items, "wooden_pick", i as u32 + 1)),
                1,
            );
        }
        assert!(game.set_block(f, AIR).is_none());
        assert!(game.set_block(at, AIR).is_none());
        let mut player = PlayerInv::new();
        player.inv.set(0, Some(a));
        player.inv.set(1, Some(b));
        game.apply_damage(DamageSource::Command, 999);
        let mut s = Survival {
            inv: &mut player,
            items: &items,
            mode: Mode::Survival,
        };
        let pos = game
            .frame_with(&FrameInput::default(), 0.016, &mut s)
            .died
            .unwrap()
            .relic
            .unwrap();
        assert!(player.inv.slots().iter().all(Option::is_none));
        assert!(game.respawn());
        game.save().unwrap();
        (at, f, pos)
    };
    let (mut game, _) = dir.open();
    let (items, _) = game.shared_catalog();
    let c = game.chest_at(chest).unwrap();
    let stack = c.read().unwrap().slots()[0].unwrap();
    assert_eq!(items.entry(stack, "unknown").unwrap(), [0, 255, 0]);
    assert_wear(&items, stack, 7);
    assert_wear(&items, c.read().unwrap().slots()[1].unwrap(), 8);
    let f = game.furnace_at(furnace).unwrap();
    for i in 0..4 {
        assert_wear(&items, f.read().unwrap().slot(i).unwrap(), i as u32 + 1);
    }
    let c = game.chest_at(relic).unwrap();
    let mut player = PlayerInv::new();
    for i in 0..2 {
        let mut c = c.write().unwrap();
        let stack = c.slots()[i].unwrap();
        c.set_slot(i, player.give(&items, stack));
        assert_wear(&items, player.inv.get(i).unwrap(), 7 + i as u32);
    }
    game.save().unwrap();
    drop(game);
    let (mut game, _) = dir.open();
    assert_eq!(game.chest_at(relic).unwrap().read().unwrap().total(), 0);
}

#[test]
fn utf8_limit_preflights_both_domains_before_any_write() {
    let dir = Save::new("text");
    let (mut game, at) = dir.open();
    game.set_block(at, game.registry().lookup("base:furnace").unwrap())
        .unwrap();
    let p = at.offset([1, 0, 0]);
    game.set_block(p, game.registry().lookup("base:chest").unwrap())
        .unwrap();
    let chest = game.chest_at(p).unwrap();
    let f = game.furnace_at(at).unwrap();
    let good = format!("{}汉", "a".repeat(65532));
    f.write().unwrap().active_recipe = Some(good.clone());
    game.save().unwrap();
    let read = || {
        let store = mw_save::DirStore::open_readonly(&dir.0, &mw_world::Registry::new()).unwrap();
        let domains = ["chests", "furnaces"].map(|k| store.read_state_checked(k).unwrap().unwrap());
        (store.generation().unwrap(), domains)
    };
    let prev = read();
    assert!(prev.1[1].windows(3).any(|s| s == "汉".as_bytes()));
    let items = game.items();
    let stack = tagged(items, "stone", 8);
    chest.write().unwrap().give(stack);
    for value in [format!("a{good}"), "b".repeat(65536)] {
        f.write().unwrap().active_recipe = Some(value);
        let err = game.save().unwrap_err();
        assert!(err.contains("65536") && err.contains("furnaces"), "{err}");
        assert_eq!(read(), prev);
    }
    f.write().unwrap().active_recipe = None;
    chest.write().unwrap().give(
        game.items()
            .with_entry(stack, &"z".repeat(65536), Some(vec![1])),
    );
    assert!(game.save().unwrap_err().contains("chests"));
    assert_eq!(read(), prev);
}

#[test]
fn pending_placement_followed_by_eviction_preserves_both_containers() {
    use mw_play::{Chests, Furnaces};
    use mw_world::{Chunk, World};
    let game = VoxelGame::new(1, common::cfg()).unwrap();
    let (items, _) = game.shared_catalog();
    let tagged = tagged(&items, "wooden_pick", 12);
    let mut chests = Chests::new(game.registry(), items);
    let mut furnaces = Furnaces::new(game.registry());
    let mut world = World::new();
    let a = BlockPos::new(1, 2, 1);
    let b = a.offset([1, 0, 0]);
    world.insert_chunk(a.chunk(), Chunk::default());
    world.set_block(a, game.registry().lookup("base:chest").unwrap());
    world.set_block(b, game.registry().lookup("base:furnace").unwrap());
    chests
        .chest_at(&world, a)
        .unwrap()
        .write()
        .unwrap()
        .give(tagged);
    furnaces
        .furnace_at(&world, b)
        .unwrap()
        .write()
        .unwrap()
        .output = Some(tagged);
    world.remove_chunk(a.chunk());
    let events = world.drain_events();
    assert!(chests.on_events(&world, &events).is_empty());
    assert!(furnaces.on_events(&world, &events).is_empty());
    assert_eq!(
        chests.chest_at(&world, a).unwrap().read().unwrap().slots()[0],
        Some(tagged)
    );
    assert_eq!(
        furnaces.peek(b).unwrap().read().unwrap().output,
        Some(tagged)
    );
}

#[test]
fn saving_immediately_after_replacement_cannot_commit_duplicate_positions() {
    let dir = Save::new("swap");
    let (mut game, at) = dir.open();
    let chest = game.registry().lookup("base:chest").unwrap();
    let furnace = game.registry().lookup("base:furnace").unwrap();
    game.set_block(at, chest).unwrap();
    let stone = ItemStack::new(game.items().id("stone").unwrap(), 3);
    game.chest_at(at).unwrap().write().unwrap().give(stone);
    game.set_block(at, furnace).unwrap();
    assert!(game.chest_at(at).is_none());
    let tool = tagged(game.items(), "wooden_pick", 12);
    game.furnace_at(at).unwrap().write().unwrap().output = Some(tool);
    for _ in 0..2 {
        game.save().unwrap();
        assert_eq!(game.loose_items().map(|s| s.count).sum::<u32>(), 3);
    }
    drop(game);
    let (mut game, _) = dir.open();
    assert!(game.chest_at(at).is_none());
    let output = game.furnace_at(at).unwrap().read().unwrap().output.unwrap();
    assert_wear(game.items(), output, 12);
}
