use super::*;
use mw_play::disk_for;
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

fn count(vui: &mut VoxelUi, key: u32) -> u32 {
    vui.ui.with_survival(|s| s.inv.inv.count(ItemId(key)))
}

#[test]
fn terminal_page_takes_to_the_bag_and_stores_the_held_stack_back() {
    let mut g = game();
    let f = g.player().body.pos;
    let base = BlockPos::new(f.x as i32 + 3, f.y as i32 + 6, f.z as i32);
    for (dx, name) in [
        (0, "base:vault_rack"),
        (1, "base:vault_line_light"),
        (2, "base:vault_term"),
    ] {
        let b = g.registry().lookup(name).unwrap();
        g.set_block(base.offset([dx, 0, 0]), b);
    }
    g.frame(&FrameInput::default(), 0.016);
    let term = base.offset([2, 0, 0]);
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.open_terminal(&mut g, term);
    assert!(!matches!(vui.ui.ui.screen, Screen::Vault(_)) || vui.terminal.is_some());
    g.vault()
        .unwrap()
        .racks()
        .insert(base, 0, disk_for("vault_disk_1").unwrap())
        .unwrap();
    let key = g.items().id("vault_resonite_dust").unwrap().0;
    assert_eq!(g.vault_put_item(term, key, 200), 200);

    vui.open_terminal(&mut g, term);
    assert!(matches!(vui.ui.ui.screen, Screen::Vault(_)));
    vui.ui
        .with_survival(|s| *s.inv = mw_items::PlayerInv::new());
    let before = count(&mut vui, key);
    let take = UiAction::VaultTake {
        fluid: false,
        key,
        amount: 64,
    };
    vui.vault_action(&mut g, &take);
    assert_eq!(count(&mut vui, key), before + 64, "一组进了背包");
    let Screen::Vault(s) = &vui.ui.ui.screen else {
        panic!("终端页应当还开着")
    };
    assert_eq!(s.rows()[0].count, 136, "页面显示取后的数量");

    vui.ui
        .with_survival(|s| s.inv.inv.set(20, Some(ItemStack::new(ItemId(key), 10))));
    vui.vault_action(&mut g, &UiAction::VaultPut { slot: 20 });
    let Screen::Vault(s) = &vui.ui.ui.screen else {
        panic!()
    };
    assert_eq!(s.rows()[0].count, 146);
    assert_eq!(
        vui.ui.with_survival(|s| s.inv.inv.get(20)),
        None,
        "背包里那一组存走了"
    );
    vui.ui
        .with_survival(|s| s.inv.cursor.0 = Some(ItemStack::new(ItemId(key), 5)));
    vui.vault_action(&mut g, &UiAction::VaultPutCursor { one: true });
    let held = vui.ui.with_survival(|s| s.inv.cursor.0).unwrap();
    assert_eq!(held.count, 4, "右键只存一件");
    vui.vault_action(&mut g, &UiAction::VaultPutCursor { one: false });
    assert_eq!(vui.ui.with_survival(|s| s.inv.cursor.0), None);
    assert_eq!(g.vault_disk_use(term).used, 151);
}
