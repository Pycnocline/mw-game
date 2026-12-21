//! 合成终端的合成区：摆放出预览，点成品从网络取料、成品进背包。

use crate::voxel_ui::VoxelUi;
use mw_items::{ItemId, Kind};
use mw_play::{disk_for, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_ui::{Screen, UiAction};
use mw_world::{BlockPos, BlockRegistry};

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

#[test]
fn the_crafting_grid_takes_materials_from_the_network_and_gives_the_product() {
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
    g.vault()
        .unwrap()
        .racks()
        .insert(base, 0, disk_for("vault_disk_1").unwrap())
        .unwrap();
    // 找一个 3×3 以内的有序配方，把摆放铺在左上角。
    let (pattern, out, need) = {
        let r = g
            .recipes()
            .all()
            .iter()
            .find(|r| {
                matches!(&r.kind, Kind::Shaped { w, h, .. } if *w <= 3 && *h <= 3)
                    && (r.station == "hand" || r.station == "workbench")
            })
            .expect("底座至少有一个有序合成配方");
        let Kind::Shaped { w, cells, .. } = &r.kind else {
            unreachable!()
        };
        let mut p = [None; 9];
        for (i, c) in cells.iter().enumerate() {
            p[(i / w) * 3 + i % w] = c.map(|c| c.0);
        }
        (p, r.output, r.ingredients())
    };
    for s in &need {
        assert_eq!(g.vault_put_item(term, s.item.0, s.count * 3), s.count * 3);
    }

    let mut vui = VoxelUi::new(&g).unwrap();
    vui.open_terminal(&mut g, term);
    assert!(matches!(vui.ui.ui.screen, Screen::Vault(_)));
    vui.ui
        .with_survival(|s| *s.inv = mw_items::PlayerInv::new());
    let preview = g.vault_craft_preview(term, &pattern).unwrap();
    assert_eq!(
        (preview.item, preview.count, preview.ready),
        (out.item.0, out.count, true)
    );

    vui.vault_action(
        &mut g,
        &UiAction::VaultCraft {
            pattern,
            all: false,
        },
    );
    let bag = vui.ui.with_survival(|s| s.inv.inv.count(out.item));
    assert_eq!(bag, out.count, "成品进了背包");
    let left = |g: &mut VoxelGame, k: u32| g.vault_take_item(term, k, u32::MAX);
    // 一次做走一份材料：每种配料剩 2 倍用量。
    for s in &need {
        assert_eq!(left(&mut g, s.item.0), s.count * 2);
    }
    // 材料没了就做不出，也不会半做：预览显示不足，制作无动作。
    let preview = g.vault_craft_preview(term, &pattern).unwrap();
    assert!(!preview.ready);
    vui.vault_action(&mut g, &UiAction::VaultCraft { pattern, all: true });
    assert_eq!(
        vui.ui
            .with_survival(|s| s.inv.inv.count(ItemId(out.item.0))),
        bag
    );
}
