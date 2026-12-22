//! 真服务端加真客户端：机器开工后客户端画面跟着转；拿着压板线的一件对准已放好的一件，
//! 服务端按同一规则接到空头上；伸进没有编辑权的区块时整台不放。
mod rig_yard;

use glam::Vec3;
use mw_items::{ItemStack, PlayerInv};
use mw_net::{Mode, NetSession, PlayerId, RemoteChunkSource, RemoteConfig, Trust};
use mw_network::{
    authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm},
    identity::Identity,
    Server,
};
use mw_play::{default_items, PackConfig, VoxelGame};
use mw_player::FrameInput;
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_scene::voxel::rig::Look;
use mw_world::BlockRegistry;
use rig_yard::{models, owned, terrain, Player, CRUSHER, FLOOR, FUEL, FURNACE, GENERATOR, INSERT};
use std::time::{Duration, Instant};

const TICKET: [u8; 32] = [51; 32];

#[test]
fn machines_move_and_line_pieces_join_online() {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path().join("live");
    let models = models();
    let open = |source| {
        let (cfg, packs) = (Default::default(), PackConfig::default());
        VoxelGame::open_remote(&models, source, Vec3::ZERO, cfg, packs).unwrap()
    };
    let blocks = open(RemoteChunkSource::pair().0);
    let meta = WorldMeta {
        spawn: Some([8, i64::from(FLOOR), 8]),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(&dir, blocks.registry(), meta).unwrap();
    store.begin_batch();
    for (pos, chunk) in &terrain(blocks.registry()) {
        store.put(*pos, chunk);
    }
    store.flush().unwrap();
    drop(store);

    let mut grants = AuthorityGrants::new();
    for c in owned() {
        grants
            .grant(hash_ticket(&TICKET), PlayerId(1), 1, c)
            .unwrap();
    }
    grants.grant_commands(PlayerId(1), [CommandPerm::Give]);
    // 新存档没有记过启用了哪些玩法包，直接全开。
    let cfg = AuthorityConfig {
        restore_packs: false,
        ..AuthorityConfig::from_saved(&dir, grants)
    };
    let bus = AuthorityService::open(cfg).unwrap();
    let id = Identity::load_or_create(&home.path().join("cert")).unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    let server = rt
        .block_on(Server::bind("127.0.0.1:0".parse().unwrap(), Mode::Tcp, &id))
        .unwrap()
        .with_authority(bus.clone());
    let addr = server.local_addr();
    let task = rt.spawn(server.run());
    let (source, requests) = RemoteChunkSource::pair();
    let game = open(source.clone());
    let cfg = RemoteConfig {
        expected_packs: bus.requirements().clone(),
        appearance_pack: None,
        addr,
        trust: Trust::Pinned(id.fingerprint()),
        ticket: TICKET,
        mode: Mode::Tcp,
    };
    let session = NetSession::connect_with_source(cfg, game.registry_arc(), source, requests);
    session.set_loaded_chunks(owned());
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut p = Player {
        game,
        session,
        bus,
        inv,
        last: Instant::now(),
        due: Duration::ZERO,
        given: 0,
        refused: 0,
        clicked: None,
    };
    p.run("进场", |p| {
        let there = |at| p.game.block(at).is_some_and(|b| b.0 != 0);
        p.game.remote_ready() && there(FURNACE) && there(CRUSHER)
    });

    // 第一格是主机架，手里拿着的就是它。
    p.give("press_t5", 1);
    p.give("coal", 8);
    p.give("copper_ore", 2);
    assert_eq!(p.look_of(CRUSHER), Some(Look::Idle));
    p.load(GENERATOR, FUEL, "coal");
    p.load(CRUSHER, INSERT, "copper_ore");
    p.run("粉碎机转起来", |p| {
        p.look_of(CRUSHER) == Some(Look::Run)
    });
    p.run("料用完停下", |p| {
        p.look_of(CRUSHER) == Some(Look::Idle)
    });

    // 对准加热炉右键：主机架紧贴着接在东头。
    let press = ItemStack::new(items.id("press_t5").unwrap(), 1);
    p.inv.inv.set(0, Some(press));
    let look = &mut p.game.player_mut().look;
    (look.yaw, look.pitch) = (180f32.to_radians(), -0.2);
    p.frame(&FrameInput::default());
    p.frame(&FrameInput {
        use_pressed: true,
        use_held: true,
        ..FrameInput::default()
    });
    let joined = FURNACE.offset([13, 0, 0]);
    let press = p.game.registry().lookup("base:press_t5");
    assert_eq!(p.game.block(joined), press, "本机立刻显示");
    p.run("服务端放下", |p| p.bus.placements().unwrap() > 0);
    let first = p.bus.placements().unwrap();
    for _ in 0..60 {
        p.frame(&FrameInput::default());
    }
    assert_eq!(p.refused, 0);
    assert_eq!(p.game.block(joined), press, "服务端认同接的位置");

    // 再接一台机架；冷却段就要伸到 x = 32 以东，那里没有编辑权，服务端整台不放。
    p.give("mill_stand", 1);
    p.click_again();
    p.run("第二台接上", |p| p.bus.placements().unwrap() > first);
    let second = p.bus.placements().unwrap();
    p.give("mill_cooling", 1);
    p.click_again();
    p.run("伸进别人地里被拒", |p| p.refused > 0);
    assert_eq!(p.bus.placements().unwrap(), second);
    p.session.disconnect();
    task.abort();
}
