//! 树叶枯萎、剪刀完整采集与准星提示的端到端测试。

use glam::Vec2;
use mw_items::{ItemStack, PlayerInv};
use mw_play::{default_items, Mode, Survival, VoxelGame};
use mw_player::{FrameInput, Hit};
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, MiningTool, ToolKind, AIR};
use std::path::PathBuf;

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mw-play-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn settle(g: &mut VoxelGame, s: &mut Survival) {
    for _ in 0..300 {
        g.frame_with(&FrameInput::default(), 1.0 / 64.0, s);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

fn inv_count(s: &Survival, key: &str) -> u32 {
    s.inv
        .inv
        .slots()
        .iter()
        .flatten()
        .filter(|st| s.items.get(st.item).key == key)
        .map(|st| st.count)
        .sum()
}

fn loose_count(g: &VoxelGame, s: &Survival, key: &str) -> u32 {
    g.loose_items()
        .filter(|d| s.items.get(mw_items::ItemId(d.item)).key == key)
        .map(|d| d.count)
        .sum()
}

fn mine_at(g: &mut VoxelGame, s: &mut Survival, at: BlockPos) {
    let stand = glam::Vec3::new(at.x as f32 + 0.5, at.y as f32 + 1.0, at.z as f32 + 0.5);
    g.player_mut().teleport(stand);
    let look = FrameInput {
        mouse_delta: Vec2::new(0., 4000.),
        ..FrameInput::default()
    };
    g.frame_with(&look, 0.5, s);
    let attack = FrameInput {
        attack_held: true,
        ..FrameInput::default()
    };
    for _ in 0..1000 {
        g.frame_with(&attack, 0.016, s);
        if g.block(at) == Some(AIR) {
            return;
        }
    }
    panic!("未能挖开 {at:?}");
}

#[test]
fn crosshair_hints_distinguish_clearable_and_shears_harvest() {
    let (items, _) = default_items().unwrap();
    let mut g = VoxelGame::open(None, 7, cfg()).unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    settle(&mut g, &mut s);
    let p = g.player().body.pos.floor().as_ivec3();
    let at = BlockPos::new(p.x + 1, p.y, p.z);
    let hit = Some(Hit {
        cell: glam::IVec3::new(at.x, at.y, at.z),
        normal: glam::IVec3::Y,
        distance: 1.0,
    });
    let shears = MiningTool {
        kind: ToolKind::Shears,
        tier: 1,
        speed_pct: 600,
    };
    let axe = MiningTool {
        kind: ToolKind::Axe,
        tier: 3,
        speed_pct: 550,
    };
    for name in [
        "base:leaves",
        "base:leaves_birch",
        "base:grass_tuft",
        "base:tall_grass",
    ] {
        g.set_block(at, g.registry().lookup(name).unwrap());
        let bare = g.look_info_held(hit, false, None).unwrap().lines.join("\n");
        let with_axe = g
            .look_info_held(hit, false, Some(axe))
            .unwrap()
            .lines
            .join("\n");
        let ok = g
            .look_info_held(hit, false, Some(shears))
            .unwrap()
            .lines
            .join("\n");
        assert!(
            bare.contains("可清除") && bare.contains("剪刀"),
            "{name}: {bare}"
        );
        assert!(
            with_axe.contains("可清除") && with_axe.contains("剪刀"),
            "{name}: {with_axe}"
        );
        assert!(ok.contains("可完整采集"), "{name}: {ok}");
    }
    // 草皮土沿用铲的提示，不要求剪刀。
    g.set_block(at, g.registry().lookup("base:grass").unwrap());
    let grass_bare = g.look_info_held(hit, false, None).unwrap().lines.join("\n");
    assert!(!grass_bare.contains("剪刀"), "{grass_bare}");
}

#[test]
fn shears_roundtrip_and_support_removal_cannot_bypass_shears() {
    let d = dir("shears-roundtrip");
    let (items, _) = default_items().unwrap();
    let shears_id = items.id("shears").unwrap();
    let mut g = VoxelGame::open(Some(d.clone()), 42, cfg()).unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    settle(&mut g, &mut s);
    let f = g.player().body.pos;
    let at = BlockPos::new(
        f.x.floor() as i32 + 2,
        f.y.floor() as i32 + 2,
        f.z.floor() as i32,
    );
    let stone = g.registry().lookup("base:stone").unwrap();
    let grass_tuft = g.registry().lookup("base:grass_tuft").unwrap();

    // 剪刀完整采集草丛、高草、树叶与桦树叶，种属独立且不附带纤维。
    for key in ["grass_tuft", "tall_grass", "leaves", "leaves_birch"] {
        for slot in 0..s.inv.inv.len() {
            s.inv.inv.set(slot, None);
        }
        s.inv.inv.set(0, Some(ItemStack::new(shears_id, 1)));
        let block = g.registry().lookup(&format!("base:{key}")).unwrap();
        g.set_block(at, stone);
        g.set_block(at.offset([0, 1, 0]), block);
        mine_at(&mut g, &mut s, at.offset([0, 1, 0]));
        assert_eq!(inv_count(&s, key) + loose_count(&g, &s, key), 1, "{key}");
        assert_eq!(
            inv_count(&s, "fiber") + loose_count(&g, &s, "fiber"),
            0,
            "{key}"
        );
        let item = s.items.id(key).unwrap();
        assert_eq!(g.bindings().block_of(item), Some(block), "{key}");
    }

    // 拆掉草丛下方的石头：不得掉出草丛本体，只能掉出纤维。
    for slot in 0..s.inv.inv.len() {
        s.inv.inv.set(slot, None);
    }
    g.set_block(at, stone);
    g.set_block(at.offset([0, 1, 0]), grass_tuft);
    g.frame_with(&FrameInput::default(), 0.06, &mut s);
    g.set_block(at, AIR);
    for _ in 0..40 {
        g.frame_with(&FrameInput::default(), 0.06, &mut s);
    }
    assert_eq!(g.block(at.offset([0, 1, 0])), Some(AIR));
    assert_eq!(
        inv_count(&s, "grass_tuft") + loose_count(&g, &s, "grass_tuft"),
        0
    );
    assert_eq!(inv_count(&s, "fiber") + loose_count(&g, &s, "fiber"), 1);

    g.save().unwrap();
    drop(g);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn leaf_decay_runs_gradually_after_chopping_log_and_survives_save_reload() {
    let d = dir("leaf-decay-save");
    let (items, _) = default_items().unwrap();
    let (origin, crown) = {
        let mut g = VoxelGame::open(Some(d.clone()), 77, cfg()).unwrap();
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        settle(&mut g, &mut s);
        let f = g.player().body.pos;
        let o = BlockPos::new(
            f.x.floor() as i32 + 3,
            f.y.floor() as i32 + 4,
            f.z.floor() as i32,
        );
        let log = g.registry().lookup("base:log").unwrap();
        let leaves = g.registry().lookup("base:leaves").unwrap();
        g.set_block(o, log);
        let mut crown = Vec::new();
        for dy in -1..=1 {
            for dx in -1..=1 {
                for dz in -1..=1 {
                    if dx == 0 && dy == 0 && dz == 0 {
                        continue;
                    }
                    let p = o.offset([dx, dy, dz]);
                    g.set_block(p, leaves);
                    crown.push(p);
                }
            }
        }
        g.frame_with(&FrameInput::default(), 0.06, &mut s);
        assert!(crown.iter().all(|&p| g.block(p) == Some(leaves)));
        // 砍下原木后立即保存：树冠尚未清空，不掉树叶本体。
        g.set_block(o, AIR);
        g.frame_with(&FrameInput::default(), 0.06, &mut s);
        assert!(g.pending_leaves() > 0);
        assert_eq!(inv_count(&s, "leaves") + loose_count(&g, &s, "leaves"), 0);
        g.save().unwrap();
        (o, crown)
    };
    let mut g = VoxelGame::open(Some(d.clone()), 77, cfg()).unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let leaves = g.registry().lookup("base:leaves").unwrap();
    let mut saw_partial = false;
    for _ in 0..300 {
        g.frame_with(&FrameInput::default(), 0.0, &mut s);
        if g.block(origin).is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    for _ in 0..80 {
        g.frame_with(&FrameInput::default(), 0.06, &mut s);
        let left = crown
            .iter()
            .filter(|&&p| g.block(p) == Some(leaves))
            .count();
        if left > 0 && left < crown.len() {
            saw_partial = true;
        }
    }
    assert!(saw_partial, "读档后仍分批枯萎");
    assert!(crown.iter().all(|&p| g.block(p) == Some(AIR)));
    assert_eq!(inv_count(&s, "leaves") + loose_count(&g, &s, "leaves"), 0);
    drop(g);
    let _ = std::fs::remove_dir_all(d);
}
