//! 同料多产物的机器：玩家选定配方后按该配方生产，选择随存档保留。
use mw_machine::{register_machine_blocks, ItemIo, Machine};
use mw_mod_machine::Workshop;
use mw_runtime::MemoryStore;
use mw_world::{coord, BlockDef, BlockPos, BlockRegistry, Chunk, Registry, World, AIR, CHUNK_SIZE};

fn at(x: i32) -> BlockPos {
    // 电缆和发电机留在前一个区块，单独验证机器卸载后的查配方行为。
    BlockPos::new(coord(CHUNK_SIZE - 2 + x), 0, 0)
}

fn setup(device: &str, saved: Option<(u64, &mut MemoryStore)>) -> (Workshop, World) {
    let mut blocks = Registry::new();
    if saved.is_some() {
        // 读档时改变注册顺序，方块编号不能沿用旧局的值。
        blocks
            .register(BlockDef::solid("test:before_machines", 0))
            .unwrap();
    }
    register_machine_blocks(&mut blocks).unwrap();
    let mut shop = Workshop::new(&blocks).unwrap();
    let mut world = World::new();
    world.insert_chunk(at(0).chunk(), Chunk::filled(AIR));
    world.insert_chunk(at(2).chunk(), Chunk::filled(AIR));
    world.drain_events();
    if let Some((time, store)) = saved {
        // 方块域只存生产与电力。宿主单独给出恢复时刻。
        shop.advance(time).unwrap();
        assert!(shop.load_blocks(store).is_empty());
    }
    for (x, name) in [(0, "base:generator"), (1, "base:cable"), (2, device)] {
        world.set_block(at(x), blocks.lookup(name).unwrap());
    }
    let events = world.drain_events();
    shop.factory.on_events(&world, &events);
    (shop, world)
}

fn factory(device: &str) -> (Workshop, World) {
    let (mut shop, world) = setup(device, None);
    let coal = shop.items().id("coal").unwrap().0;
    let f = &mut shop.factory;
    assert_eq!(f.power.insert_fuel(f.plant.grid_mut(), at(0), coal, 1), 1);
    (shop, world)
}

fn feed(shop: &mut Workshop, item: &str, count: u32) {
    let id = shop.items().id(item).unwrap().0;
    assert_eq!(
        shop.with_machine(at(2), |m| m.insert(id, count)),
        Some(count)
    );
}

const DEVICE: &str = "base:former_t1";

/// 找到成型机里被至少两条产物不同的配方共用的输入物品，返回（物品，配方甲，配方乙）。
fn shared_input(shop: &Workshop) -> (u32, mw_machine::Recipe, mw_machine::Recipe) {
    let recipes = shop.recipes_at(at(2));
    for a in &recipes {
        let Some(&(item, _)) = a.inputs.first() else {
            continue;
        };
        let other = recipes
            .iter()
            .find(|b| b.inputs.first().map(|i| i.0) == Some(item) && b.outputs != a.outputs);
        if let Some(b) = other {
            return (item, a.clone(), b.clone());
        }
    }
    panic!("成型机没有同料多产物的配方");
}

fn produced(shop: &Workshop) -> Vec<(u32, u32)> {
    shop.read_machine(at(2), |m| m.capture().output)
        .unwrap()
        .into_iter()
        .filter(|s| s.count > 0)
        .map(|s| (s.item, s.count))
        .collect()
}

#[test]
fn pinned_recipe_decides_the_product_and_unpinned_keeps_table_order() {
    let (mut shop, _) = factory(DEVICE);
    let (item, first, second) = shared_input(&shop);
    // 自动模式取表中靠前的配方。
    assert_eq!(shop.set_recipe_choice(at(2), None), Ok(()));
    let name = shop.items().get(mw_items::ItemId(item)).key.clone();
    feed(&mut shop, &name, 64);
    shop.advance(0).unwrap();
    let auto = shop.read_machine(at(2), |m| m.capture().order).unwrap();
    let auto_id = auto.unwrap().recipe.id;
    // 自动选的是同料配方中排在最前的一条，而且不是我们之后要指定的乙。
    let ids: Vec<u32> = shop.recipes_at(at(2)).iter().map(|r| r.id).collect();
    let rank = |id| ids.iter().position(|&x| x == id).unwrap();
    assert!(rank(auto_id) <= rank(first.id).min(rank(second.id)));
    // 指定配方取消当前订单，之后按所选配方生产。
    shop.set_recipe_choice(at(2), Some(second.id)).unwrap();
    assert_eq!(
        shop.read_machine(at(2), |m| m.recipe_choice()),
        Some(Some(second.id))
    );
    assert!(shop
        .read_machine(at(2), |m| m.capture().order)
        .unwrap()
        .is_none());
    // 已在做的批次照旧完成；单槽机器空出来后才按所选配方接新批次。
    shop.advance(3_000).unwrap();
    let state = shop.read_machine(at(2), Machine::capture).unwrap();
    assert_eq!(state.order.unwrap().recipe.id, second.id);
    assert_eq!(state.batches.len(), 1);
    assert_eq!(state.batches[0].recipe_id, second.id);
    assert_eq!(
        produced(&shop),
        vec![(first.outputs[0].0, first.outputs[0].1)]
    );
}

#[test]
fn choice_is_checked_and_survives_a_save() {
    let (mut shop, _) = factory(DEVICE);
    let (_, _, second) = shared_input(&shop);
    assert!(shop.set_recipe_choice(at(2), Some(u32::MAX)).is_err());
    assert!(shop.set_recipe_choice(at(9), None).is_err());
    shop.set_recipe_choice(at(2), Some(second.id)).unwrap();
    let mut store = MemoryStore::default();
    assert!(shop.save_blocks(&mut store).is_empty());
    let (shop, _) = setup(DEVICE, Some((shop.now_ms(), &mut store)));
    assert_eq!(
        shop.read_machine(at(2), |m| m.recipe_choice()),
        Some(Some(second.id))
    );
}

#[test]
fn unpinned_machines_save_without_a_choice_and_equality_sees_it() {
    let (mut shop, _) = factory(DEVICE);
    let before = shop.read_machine(at(2), Machine::capture).unwrap();
    assert_eq!(before.choice, None);
    let (_, a, _) = shared_input(&shop);
    shop.set_recipe_choice(at(2), Some(a.id)).unwrap();
    let after = shop.read_machine(at(2), Machine::capture).unwrap();
    assert_ne!(before, after);
    assert!(produced(&shop).is_empty());
}
