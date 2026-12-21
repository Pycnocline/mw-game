use super::*;
use mw_items::{ItemId, Kind};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_ui::Screen;
use mw_world::BlockRegistry;

fn game() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::open(None, 2026, cfg).unwrap();
    for _ in 0..300 {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    g
}

fn id(g: &VoxelGame, key: &str) -> u32 {
    g.items().id(key).unwrap().0
}

#[test]
fn a_card_written_at_the_encoder_is_filed_under_the_assembler() {
    let mut g = game();
    let f = g.player().body.pos;
    let base = BlockPos::new(f.x as i32 + 3, f.y as i32 + 6, f.z as i32);
    let row = [
        "base:vault_term_card",
        "base:vault_line_light",
        "base:vault_line_light",
        "base:vault_term_feed",
    ];
    for (dx, name) in row.iter().enumerate() {
        let b = g.registry().lookup(name).unwrap();
        g.set_block(base.offset([dx as i32, 0, 0]), b);
    }
    let asm = base.offset([1, 0, 1]);
    let b = g.registry().lookup("base:vault_assembler").unwrap();
    g.set_block(asm, b);
    g.frame(&FrameInput::default(), 0.016);
    let (encoder, feed) = (base, base.offset([3, 0, 0]));

    let mut vui = VoxelUi::new(&g).unwrap();
    vui.ui.with_survival(|s| *s.inv = PlayerInv::new());
    let blank = id(&g, "vault_rcard_blank");
    vui.ui.with_survival(|s| {
        s.inv.inv.set(1, Some(ItemStack::new(ItemId(blank), 1)));
    });
    vui.open_terminal(&mut g, encoder);
    assert!(matches!(vui.ui.ui.screen, Screen::Pattern(_)));

    // 取一条有序的工作台配方照着摆。
    let mut cells = PatternCells::default();
    for r in g.recipes().all() {
        if let Kind::Shaped { w, cells: c, .. } = &r.kind {
            for (i, item) in c.iter().enumerate() {
                cells.inputs[i / w * 3 + i % w] = item.map(|i| (i.0, 1));
            }
            break;
        }
    }
    assert!(
        g.pattern_preview(&draft(&cells)).is_some(),
        "摆法应当有配方"
    );
    vui.vault_action(&mut g, &UiAction::PatternWrite(Box::new(cells.clone())));
    let count =
        |vui: &mut VoxelUi, key: u32| vui.ui.with_survival(|s| s.inv.inv.count(ItemId(key)));
    let written = id(&g, "vault_rcard_asm");
    assert_eq!(count(&mut vui, written), 1);
    assert_eq!(count(&mut vui, blank), 0, "空白卡用掉了");
    // 没有空白卡时写不出第二张。
    vui.vault_action(&mut g, &UiAction::PatternWrite(Box::new(cells)));
    assert_eq!(count(&mut vui, written), 1);

    vui.open_terminal(&mut g, feed);
    let Screen::Providers(s) = &vui.ui.ui.screen else {
        panic!("供料终端应当开分组窗口")
    };
    assert_eq!(s.groups().len(), 1);
    vui.ui.with_survival(|s| {
        let slot = (0..s.inv.inv.len())
            .find(|&i| s.inv.inv.get(i).is_some_and(|x| x.item.0 == written))
            .unwrap();
        s.inv.select(slot.min(8));
    });
    vui.vault_action(&mut g, &UiAction::PatternPut { group: 0, slot: 2 });
    let Screen::Providers(s) = &vui.ui.ui.screen else {
        panic!()
    };
    assert!(s.groups()[0].slots[2].is_some());
    assert_eq!(count(&mut vui, written), 0);

    vui.vault_action(&mut g, &UiAction::PatternTake { group: 0, slot: 2 });
    assert_eq!(count(&mut vui, written), 1, "取下的卡回到背包");
    assert!(g.pattern_eject(asm, 2).is_none());
}
