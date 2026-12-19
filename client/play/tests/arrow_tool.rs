#![cfg(feature = "factory")]
use glam::Vec2;
use mw_items::{ItemStack, PlayerInv};
use mw_logistics::conduit::{block_name, Family};
use mw_play::default_items;
use mw_play::{Mode, Survival, VoxelGame, ARROW_ITEM};
use mw_player::{FrameInput, MoveInput};
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};

/// 低头站稳，返回脚下被瞄准的格子。
fn aim_down(g: &mut VoxelGame, s: &mut Survival) -> BlockPos {
    let look = FrameInput {
        mouse_delta: Vec2::new(0., 4000.),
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

fn click(g: &mut VoxelGame, s: &mut Survival, sneak: bool) -> Vec<String> {
    let input = FrameInput {
        use_pressed: true,
        movement: MoveInput {
            sneak,
            ..MoveInput::default()
        },
        ..FrameInput::default()
    };
    g.frame_with(&input, 0.016, s).notices
}

#[test]
fn the_flow_tool_sets_an_arrow_along_the_look_and_sneak_clears_it() {
    let (items, _) = default_items().unwrap();
    let mut g = VoxelGame::new(7, StreamConfig::default()).unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let tool = items.id(ARROW_ITEM).expect("物品表里有流向扳手");
    *inv.inv.slot_mut(0) = Some(ItemStack::new(tool, 1));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let at = aim_down(&mut g, &mut s);
    assert!(
        click(&mut g, &mut s, false).is_empty(),
        "不是管线时什么也不做"
    );
    assert!(g.conduits().unwrap().arrows().is_empty());

    let id = g
        .registry()
        .lookup(&block_name(Family::ItemPipe, 0))
        .unwrap();
    g.set_block(at, id);
    let below = BlockPos::new(at.x, at.y - 1, at.z);
    g.set_block(below, id);
    let notes = click(&mut g, &mut s, false);
    assert_eq!(notes, vec!["流向已设置".to_string()]);
    let below = BlockPos::new(at.x, at.y - 1, at.z);
    assert_eq!(
        g.conduits().unwrap().arrows().get(at),
        Some(below),
        "朝视线（向下）流"
    );

    assert_eq!(click(&mut g, &mut s, true), vec!["流向已清除".to_string()]);
    assert!(g.conduits().unwrap().arrows().is_empty());
}
