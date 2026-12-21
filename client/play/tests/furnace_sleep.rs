//! 熔炉休眠的对照测试：只推进醒着的熔炉，结果须与逐座推进全部熔炉逐步相同。

use mw_items::{ItemRegistry, ItemStack};
use mw_play::{Furnace, Furnaces, FURNACE_SLOTS};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, World, AIR};
use std::collections::BTreeMap;

struct Rig {
    world: World,
    block: mw_world::BlockId,
    furnaces: Furnaces,
}

fn rig() -> Rig {
    let registry = mw_play::VoxelGame::new(7, Default::default())
        .unwrap()
        .registry_arc();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    Rig {
        block: registry.lookup("base:furnace").unwrap(),
        furnaces: Furnaces::new(&*registry),
        world,
    }
}

fn at(i: u64) -> BlockPos {
    BlockPos::new(i as i32 % 8, i as i32 / 8, 3)
}

fn stack(items: &ItemRegistry, key: &str, n: u32) -> Option<ItemStack> {
    Some(ItemStack::new(items.id(key).unwrap(), n))
}

#[test]
fn stepping_only_awake_furnaces_matches_stepping_every_furnace() {
    std::thread::scope(|s| {
        for seed in 1..=8 {
            s.spawn(move || compare(seed));
        }
    });
}

fn compare(seed: u64) {
    let (items, recipes) = mw_play::default_items().unwrap();
    let mut rng = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut roll = move |n: u64| {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        (rng >> 20) % n
    };
    items.set_stack_factor(1);
    let mut r = rig();
    let mut plain: BTreeMap<BlockPos, Furnace> = BTreeMap::new();
    let (mut slept, mut moved) = (0, 0);
    for step in 0..1_500 {
        for _ in 0..roll(3) {
            let p = at(roll(40));
            match roll(12) {
                0 => {
                    r.world.set_block(p, AIR);
                    // 同批里先拆后放会保留旧记录，这里让拆除单独成批。
                    let events = r.world.drain_events();
                    r.furnaces.on_events(&r.world, &events);
                    plain.remove(&p);
                }
                1 => items.set_stack_factor(1 + roll(2) as u32),
                // 只读借出不算写入。
                2 => {
                    if let Some(f) = r.furnaces.peek(p) {
                        assert_eq!(&*f.write().unwrap(), &plain[&p]);
                    }
                }
                n => {
                    r.world.set_block(p, r.block);
                    let shared = r.furnaces.furnace_at(&r.world, p).unwrap();
                    let slot = roll(FURNACE_SLOTS as u64) as usize;
                    let key = match slot {
                        0 | 1 => ["iron_ore", "copper_ore", "sand", "log"][roll(4) as usize],
                        2 => ["coal", "stick", "plank"][roll(3) as usize],
                        _ => ["iron_ingot", "glass"][roll(2) as usize],
                    };
                    let fill = [1, 3, 63, 64][roll(4) as usize];
                    let new = stack(&items, key, fill).filter(|_| n > 4);
                    let twin = plain.entry(p).or_default();
                    for f in [&mut *shared.write().unwrap(), twin] {
                        f.set_slot(slot, None, 64);
                        f.set_slot(slot, new, 64);
                    }
                }
            }
        }
        let events = r.world.drain_events();
        r.furnaces.on_events(&r.world, &events);
        let dt = [0, 1, 16, 50, 1_000, 20_000][roll(6) as usize];
        let mut want = false;
        for f in plain.values_mut() {
            want |= f.step(&items, &recipes, dt);
        }
        let got = r.furnaces.step(&items, &recipes, dt);
        assert_eq!(got, want, "seed {seed} step {step} 的变化标志");
        assert_eq!(r.furnaces.len(), plain.len());
        for (p, f) in &plain {
            let cell = r.furnaces.peek(*p).unwrap();
            assert_eq!(&*cell.read().unwrap(), f, "seed {seed} step {step} {p:?}");
        }
        slept += usize::from(r.furnaces.active() < plain.len());
        moved += usize::from(want);
    }
    assert!(
        slept > 500 && moved > 300,
        "随机序列太单调：{slept} {moved}"
    );
}

#[test]
fn an_idle_furnace_leaves_the_active_list_and_a_write_brings_it_back() {
    let (items, recipes) = mw_play::default_items().unwrap();
    let mut r = rig();
    r.world.set_block(at(0), r.block).unwrap();
    let f = r.furnaces.furnace_at(&r.world, at(0)).unwrap();
    f.write().unwrap().inputs[0] = stack(&items, "iron_ore", 1);
    assert!(!r.furnaces.step(&items, &recipes, 50));
    assert_eq!(r.furnaces.active(), 0, "没有燃料，睡下");
    f.write().unwrap().fuel = stack(&items, "stick", 1);
    assert!(r.furnaces.step(&items, &recipes, 50));
    assert_eq!(r.furnaces.active(), 1);
    // 手里还拿着旧句柄时拆掉方块：旧炉不再推进，也不再被唤醒。
    r.world.set_block(at(0), AIR).unwrap();
    let events = r.world.drain_events();
    assert_eq!(r.furnaces.on_events(&r.world, &events).len(), 1);
    let left = f.read().unwrap().clone();
    r.world.set_block(at(1), r.block).unwrap();
    r.furnaces.furnace_at(&r.world, at(1)).unwrap();
    r.furnaces.step(&items, &recipes, 50);
    assert_eq!(*f.read().unwrap(), left);
    assert_eq!(r.furnaces.active(), 0);
}
