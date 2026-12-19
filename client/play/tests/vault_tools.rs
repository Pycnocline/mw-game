#![cfg(feature = "vault")]
use mw_items::{ItemStack, PlayerInv};
use mw_play::default_items;
use mw_play::{Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};

fn aim_down(g: &mut VoxelGame, s: &mut Survival) -> BlockPos {
    let look = FrameInput {
        mouse_delta: glam::Vec2::new(0., 4000.),
        ..FrameInput::default()
    };
    g.frame_with(&look, 0.016, s);
    for _ in 0..400 {
        let out = g.frame_with(&FrameInput::default(), 0.016, s);
        let cell = out
            .target
            .map(|h| BlockPos::new(h.cell.x, h.cell.y, h.cell.z));
        if let Some(p) = cell.filter(|&p| g.block(p).is_some()) {
            return p;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("没有瞄准到方块");
}

fn use_once(g: &mut VoxelGame, s: &mut Survival) -> Vec<String> {
    let input = FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    };
    g.frame_with(&input, 0.016, s).notices
}

#[test]
fn probe_wrench_cutter_and_compass_work_on_the_block_in_front() {
    let (items, _) = default_items().unwrap();
    let mut g = VoxelGame::new(7, StreamConfig::default()).unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let at = aim_down(&mut g, &mut s);
    let hold = |s: &mut Survival, key: &str| {
        let id = items.id(key).unwrap();
        *s.inv.inv.slot_mut(0) = Some(ItemStack::new(id, 1));
    };
    let block = |g: &VoxelGame, n: &str| g.registry().lookup(n).unwrap();

    let rack = block(&g, "base:vault_rack");
    g.set_block(at, rack);
    g.frame_with(&FrameInput::default(), 0.016, &mut s);
    hold(&mut s, "vault_tool_probe");
    assert_eq!(use_once(&mut g, &mut s), ["离线：没有挨着任何线缆或控制核"]);

    hold(&mut s, "vault_tool_wrench");
    assert_eq!(use_once(&mut g, &mut s), ["已拆下"]);
    assert_eq!(g.block(at), Some(AIR));
    let rack_item = items.id("vault_rack").unwrap();
    assert_eq!(s.inv.inv.count(rack_item), 1, "拆下的盘架进了背包");

    let crystal = block(&g, "base:vault_crystal_block");
    g.set_block(at, crystal);
    hold(&mut s, "vault_tool_cutter");
    use_once(&mut g, &mut s);
    assert_eq!(g.block(at), Some(block(&g, "base:vault_crystal_ribbed")));

    let ore = block(&g, "base:vault_ore_resonite");
    let far = at.offset([6, 0, 0]);
    // 远处的区块可能还没加载完，等它加载好再放，否则写入会被丢掉。
    for _ in 0..400 {
        if g.block(far).is_some() {
            break;
        }
        g.frame_with(&FrameInput::default(), 0.016, &mut s);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(g.set_block(far, ore).is_some(), "矿放进了已加载的区块");
    hold(&mut s, "vault_tool_compass");
    let note = use_once(&mut g, &mut s);
    assert!(note[0].starts_with("最近的共鸣矿"), "{note:?}");
}
