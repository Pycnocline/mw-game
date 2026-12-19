#![cfg(feature = "factory")]
use glam::Vec2;
use mw_items::{ItemStack, PlayerInv};
use mw_logistics::conduit::{block_name, Family};
use mw_logistics::tag_look::TagLook;
use mw_play::default_items;
use mw_play::{LabelerAction, Mode, Survival, VoxelGame};
use mw_player::FrameInput;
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
        // 没加载的区块当作实心，要等脚下真有方块再算数。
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

fn use_once(g: &mut VoxelGame, s: &mut Survival) -> Option<mw_play::LabelRequest> {
    let input = FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    };
    g.frame_with(&input, 0.016, s).label
}

#[test]
fn labeler_right_click_on_a_conduit_asks_for_the_picker() {
    let (items, _) = default_items().unwrap();
    let mut g = VoxelGame::new(7, StreamConfig::default()).unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let labeler = items.id("labeler").expect("物品表里有打标器");
    *inv.inv.slot_mut(0) = Some(ItemStack::new(labeler, 1));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let at = aim_down(&mut g, &mut s);
    assert!(use_once(&mut g, &mut s).is_none(), "不是管线时不打开");

    let id = g
        .registry()
        .lookup(&block_name(Family::ItemPipe, 0))
        .unwrap();
    g.set_block(at, id);
    let req = use_once(&mut g, &mut s).expect("管线上右键打开选择器");
    assert_eq!((req.pos, req.tag, req.existing), (at, 1, false));

    let look = TagLook {
        name: "铁线".into(),
        icon: None,
        color: None,
    };
    g.label(1, look, &LabelerAction::Cell(at)).unwrap().unwrap();
    let req = use_once(&mut g, &mut s).unwrap();
    assert_eq!((req.tag, req.existing), (1, true));
}
