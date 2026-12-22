//! 框选复制一片方块和机器设置，在别处粘贴出一份。

use mw_items::{ItemStack, PlayerInv};
use mw_play::{Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};

fn world() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::open(None, 101, cfg).unwrap();
    settle(&mut g, 200);
    g
}

fn settle(g: &mut VoxelGame, frames: u32) {
    for _ in 0..frames {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

fn base(g: &VoxelGame) -> BlockPos {
    let feet = g.player().body.pos;
    BlockPos::new(
        feet.x.floor() as i32 + 3,
        feet.y.floor() as i32 + 2,
        feet.z.floor() as i32,
    )
}

fn clear(g: &mut VoxelGame, at: BlockPos) {
    for x in 0..8 {
        for y in 0..3 {
            for z in 0..3 {
                g.set_block(at.offset([x, y, z]), AIR);
            }
        }
    }
}

#[test]
fn a_machine_and_its_recipe_are_pasted_elsewhere() {
    let mut g = world();
    let from = base(&g);
    clear(&mut g, from);
    let machine = g.registry().lookup("base:crusher").expect("粉碎机");
    let stone = g.registry().lookup("base:stone").unwrap();
    g.set_block(from, machine).unwrap();
    g.set_block(from.offset([1, 0, 0]), stone).unwrap();
    settle(&mut g, 30);
    let recipe = g.industry().unwrap().machine_recipe_options(from)[0];
    g.industry()
        .unwrap()
        .set_machine_recipe(from, Some(recipe))
        .unwrap();
    g.industry().unwrap().with_machine(from, |m| m.set_faces(5));
    let bp = g.blueprint_copy(from, from.offset([1, 0, 0])).unwrap();
    assert_eq!(bp.size, [2, 1, 1]);
    assert_eq!(
        bp.configs.get(&0),
        Some(&format!("recipe:{recipe}\nfaces:5"))
    );

    let to = from.offset([4, 0, 0]);
    let report = g.blueprint_paste(&bp, to, None);
    assert_eq!((report.placed, report.blocked), (2, 0));
    settle(&mut g, 30);
    // 设置在按键流程里套上。
    assert_eq!(g.industry().unwrap().machine_recipe(to), Some(recipe));
    let faces = g.industry().unwrap().read_machine(to, |m| m.faces());
    assert_eq!(faces, Some(5));
    // 原地再贴一次：已有东西，一格都不放。
    let again = g.blueprint_paste(&bp, to, None);
    assert_eq!((again.placed, again.blocked), (0, 2));
}

#[test]
fn survival_paste_takes_items_and_reports_what_is_missing() {
    let mut g = world();
    let from = base(&g);
    clear(&mut g, from);
    let stone = g.registry().lookup("base:stone").unwrap();
    for x in 0..3 {
        g.set_block(from.offset([x, 0, 0]), stone).unwrap();
    }
    let bp = g.blueprint_copy(from, from.offset([2, 0, 0])).unwrap();
    let (items, _) = mw_play::default_items().unwrap();
    let item = items.id("stone").unwrap();
    let mut inv = PlayerInv::new();
    inv.inv.set(0, Some(ItemStack::new(item, 2)));
    let mut survival = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let report = g.blueprint_paste(&bp, from.offset([0, 2, 0]), Some(&mut survival));
    assert_eq!(report.placed, 2);
    assert_eq!(report.missing.values().sum::<u32>(), 1);
    assert_eq!(inv.inv.count(item), 0);
}
