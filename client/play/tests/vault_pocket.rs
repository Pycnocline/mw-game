//! 随身终端：在无线接入点覆盖内右键打开网络终端，走远了打不开。
#![cfg(feature = "vault")]
use mw_items::{ItemStack, PlayerInv};
use mw_play::{default_items, Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};

fn settle(g: &mut VoxelGame, s: &mut Survival, frames: usize) {
    for _ in 0..frames {
        std::thread::sleep(std::time::Duration::from_millis(1));
        g.frame_with(&FrameInput::default(), 0.016, s);
    }
}

#[test]
fn the_pocket_terminal_opens_the_network_only_within_range() {
    let (items, _) = default_items().unwrap();
    let mut g = VoxelGame::new(7, StreamConfig::default()).unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    settle(&mut g, &mut s, 200);
    let p = g.player().body.pos;
    let feet = BlockPos::new(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32);
    let at = |dx: i32| feet.offset([dx, 5, 0]);
    let pocket = items.id("vault_tool_pocket").unwrap();
    *s.inv.inv.slot_mut(0) = Some(ItemStack::new(pocket, 1));
    let open = |g: &mut VoxelGame, s: &mut Survival| {
        let input = FrameInput {
            use_pressed: true,
            ..FrameInput::default()
        };
        std::thread::sleep(std::time::Duration::from_millis(1));
        let out = g.frame_with(&input, 0.016, s);
        (out.opened_vault, out.notices)
    };
    let (opened, notes) = open(&mut g, &mut s);
    assert_eq!(opened, None);
    assert_eq!(notes.len(), 1, "没有接入点时给提示");

    for (dx, name) in [
        (0, "base:vault_wireless_point"),
        (1, "base:vault_line_light"),
        (2, "base:vault_rack"),
    ] {
        let b = g.registry().lookup(name).unwrap();
        assert!(g.set_block(at(dx), b).is_some(), "{name}");
    }
    settle(&mut g, &mut s, 5);
    assert_eq!(open(&mut g, &mut s).0, Some(at(0)));
    assert!(g.vault_entries(at(0), &Default::default()).is_some());

    // 接入点挪到 16 格外就用不到了。
    let air = g.registry().lookup("base:air").unwrap();
    assert!(g.set_block(at(0), air).is_some());
    let far = feet.offset([0, 20, 0]);
    let point = g.registry().lookup("base:vault_wireless_point").unwrap();
    g.set_block(far, point);
    settle(&mut g, &mut s, 5);
    assert_eq!(open(&mut g, &mut s).0, None);

    // 挪回跟前，直接右键终端：绑定这张网；经随身终端取一次扣一格电。
    g.set_block(far, air);
    assert!(g.set_block(at(0), point).is_some());
    settle(&mut g, &mut s, 5);
    let v = g.vault().unwrap();
    v.racks()
        .insert(at(2), 0, mw_play::disk_for("vault_disk_1").unwrap())
        .unwrap();
    assert!(v.pocket_dock(0, at(0)));
    assert_eq!(v.pocket_charge(0), 2_000);
    let dirt = items.id("dirt").unwrap().0;
    assert_eq!(g.vault_put_item(at(0), dirt, 3), 3);
    assert_eq!(open(&mut g, &mut s).0, Some(at(0)));
    assert_eq!(g.vault_take_item(at(0), dirt, 1), 1);
    let v = g.vault().unwrap();
    assert_eq!(v.pocket_charge(0), 1_999);
    while v.pocket_spend(0) {}
    assert_eq!(g.vault_take_item(at(0), dirt, 1), 0, "没电不能取");
    assert!(g.vault().unwrap().pocket_dock(0, at(0)), "到跟前充满");
    assert_eq!(g.vault_take_item(at(0), dirt, 1), 1);
}
