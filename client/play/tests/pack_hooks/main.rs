//! Integration tests verifying Branch 1 pack-agnostic hooks:
//! custom actor registration, `NameRemap` persistence, `ActorHost::set_pose`
//! chunk-boundary indexing, attack/use/break dispatch, melee cooldown, look hooks,
//! and pack isolation.

mod mock;
mod physics;
mod physics_wiring;

use mock::{
    cfg, open_mock, settle, temp_dir, Log, MOCK_BLOCK, MOCK_ITEM, MOCK_ITEM_JSON, MOCK_KIND,
};
use mw_items::{Catalog, ItemStack, PlayerInv};
use mw_play::{
    encode_actor_names, Mode, PackConfig, Survival, VoxelGame, ACTORS_DOMAIN, ACTOR_NAMES_DOMAIN,
    WANDERER_KIND,
};
use mw_player::{FrameInput, Hit};
use mw_runtime::{ActorBook, NameTable, Reader, StateStore};
use mw_save::{ChunkStore, DirStore};
use mw_world::{BlockPos, BlockRegistry};
use std::sync::{Arc, Mutex};

#[test]
fn mock_pack_registers_actor_remaps_and_routes_interactions() {
    let dir = temp_dir("mock");
    let log = Arc::new(Mutex::new(Log::default()));
    let (mock_actor_id, saved_pose) = {
        let mut g = open_mock(Some(dir.clone()), 42, log.clone());
        settle(&mut g);
        let eye = g.player().camera().eye.as_vec3();
        let dir_vec = g.player().look.direction();
        let p = eye + dir_vec * 2.0 - glam::Vec3::Y * 0.75;
        // 悬空的生物会往下掉，给它垫一块脚下的方块。
        let feet = eye.y.floor();
        let stand = BlockPos::new(p.x.floor() as i32, feet as i32 - 1, p.z.floor() as i32);
        g.set_block(stand, g.registry().lookup(MOCK_BLOCK).unwrap())
            .unwrap();
        let pos_mm = [p.x, feet, p.z].map(|v| (v * 1e3) as i32);
        let id = g
            .spawn_actor_kind(MOCK_KIND, pos_mm, None)
            .expect("mock actor kind registered");
        let draws = g.actor_draws(&g.actor_instances(1.0));
        assert_eq!(draws.len(), 1);
        assert_eq!(draws[0].actor.kind_name, MOCK_KIND);
        let la = g
            .look_actor(eye.to_array(), dir_vec.to_array(), 5.0, false)
            .unwrap();
        assert!(la.lines.iter().any(|l| l.contains("Friendly mock critter")));

        let atk = FrameInput {
            attack_held: true,
            ..FrameInput::default()
        };
        g.frame(&atk, 0.016);
        g.frame(&atk, 0.016);
        assert_eq!(log.lock().unwrap().attacks, vec![id]);
        g.frame(&FrameInput::default(), 0.45);
        g.frame(&atk, 0.016);
        assert_eq!(log.lock().unwrap().attacks, vec![id, id]);
        g.frame(
            &FrameInput {
                use_pressed: true,
                ..FrameInput::default()
            },
            0.016,
        );
        assert_eq!(log.lock().unwrap().actor_uses, vec![id]);

        let bp = BlockPos::new(
            (eye.x + dir_vec.x * 2.0).floor() as i32,
            (eye.y + dir_vec.y * 2.0).floor() as i32,
            (eye.z + dir_vec.z * 2.0).floor() as i32,
        );
        g.set_block(bp, g.registry().lookup(MOCK_BLOCK).unwrap())
            .unwrap();
        let hit = Hit {
            cell: glam::IVec3::new(bp.x, bp.y, bp.z),
            normal: glam::IVec3::Y,
            distance: 2.0,
        };
        let lb = g.look_info(Some(hit), false).unwrap();
        assert!(lb.lines.iter().any(|l| l.contains("Mock totem ready")));

        log.lock().unwrap().move_across_chunk = Some(id);
        g.frame(&FrameInput::default(), 0.016);
        assert!(log.lock().unwrap().saw_moved_delta);
        assert!(log.lock().unwrap().steps > 0);
        let saved_pose = g.actor_record(id).unwrap().pose;
        g.save().unwrap();
        (id, saved_pose)
    };

    {
        let g_tmp = open_mock(None, 42, log.clone());
        let mut store = DirStore::open(&dir, g_tmp.registry()).unwrap();
        let remapped = NameTable::from_names(vec![
            "base:mock_dummy".into(),
            WANDERER_KIND.into(),
            MOCK_KIND.into(),
        ])
        .unwrap();
        let mut raw = store.read_state(ACTORS_DOMAIN).unwrap().unwrap();
        assert_eq!(
            ActorBook::decode_mapped(&mut Reader::new(&raw), None)
                .unwrap()
                .len(),
            1
        );
        raw[24..28].copy_from_slice(&2u32.to_le_bytes());
        store
            .write_state(ACTOR_NAMES_DOMAIN, &encode_actor_names(&remapped))
            .unwrap();
        store.write_state(ACTORS_DOMAIN, &raw).unwrap();
        store.flush().unwrap();
    }

    let g = open_mock(Some(dir.clone()), 999, log);
    let rec = g
        .actor_record(mock_actor_id)
        .expect("restored via NameRemap");
    assert_eq!(rec.pose, saved_pose);
    assert_eq!(g.actor_kind_table().name(rec.kind), Some(MOCK_KIND));

    let sandbox = VoxelGame::open_with_packs(
        &Default::default(),
        None,
        42,
        cfg(),
        Default::default(),
        PackConfig::sandbox_only(),
    )
    .unwrap();
    assert!(sandbox.registry().lookup(MOCK_BLOCK).is_none());
    assert!(sandbox.items().id(MOCK_ITEM).is_none());
    assert!(sandbox.actor_kind_table().handle(MOCK_KIND).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mock_pack_break_block_and_use_block_route_cleanly() {
    let log = Arc::new(Mutex::new(Log::default()));
    let mut g = open_mock(None, 7, log.clone());
    settle(&mut g);
    let mut inv = PlayerInv::new();
    let eye = g.player().camera().eye.as_vec3();
    let d = g.player().look.direction();
    let bp = BlockPos::new(
        (eye.x + d.x * 2.0).floor() as i32,
        (eye.y + d.y * 2.0).floor() as i32,
        (eye.z + d.z * 2.0).floor() as i32,
    );
    g.set_block(bp, g.registry().lookup(MOCK_BLOCK).unwrap())
        .unwrap();

    let mut cat = Catalog::default();
    mw_sandbox::append_items(&mut cat).unwrap();
    cat.append(MOCK_ITEM_JSON, r#"{"recipes":[]}"#).unwrap();
    let (items, _) = cat.build().unwrap();
    let wand_id = g.items().id(MOCK_ITEM).unwrap();
    inv.inv.set(0, Some(ItemStack::new(wand_id, 1)));
    {
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        g.frame_with(
            &FrameInput {
                use_pressed: true,
                ..FrameInput::default()
            },
            0.016,
            &mut s,
        );
    }
    assert_eq!(log.lock().unwrap().block_uses, vec![bp]);
    {
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        g.frame_with(
            &FrameInput {
                attack_held: true,
                ..FrameInput::default()
            },
            0.05,
            &mut s,
        );
    }
    assert_eq!(log.lock().unwrap().block_breaks, vec![bp]);
    let dropped = g.loose_items().any(|x| x.item == wand_id.0);
    let in_inv: u32 = inv
        .inv
        .slots()
        .iter()
        .flatten()
        .filter(|st| st.item == wand_id)
        .map(|st| st.count)
        .sum();
    assert!(
        dropped || in_inv > 1,
        "pack break hook should spawn mock_wand drop"
    );
}
