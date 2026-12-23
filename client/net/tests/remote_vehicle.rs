//! 真服务端加两个真客户端：一个人右键核心出发、开走、下车站在甲板上跟着走、挖一块放一块、停车，
//! 另一个人从头到尾看得见。
mod vehicle_rig;

use glam::Vec3;
use mw_net::{Mode, PlayerId, RemoteChunkSource, RemoteConfig, SessionCmd, Trust};
use mw_network::{
    authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService},
    identity::Identity,
    Server,
};
use mw_play::{PackConfig, VoxelGame};
use mw_player::FrameInput;
use mw_save::{ChunkStore, DirStore, StateStore, WorldMeta};
use mw_scene::voxel::models::Models;
use mw_world::{BlockPos, BlockRegistry};
use std::time::{Duration, Instant};
use vehicle_rig::{chunks, press, terrain, trunk_bytes, Client, Stage, CORE, FLOOR, MILL, TRUNK};

#[test]
fn two_players_share_one_car() {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path().join("live");
    let probe = RemoteChunkSource::pair().0;
    let blocks = VoxelGame::open_remote(
        &Models::default(),
        probe,
        Vec3::ZERO,
        Default::default(),
        PackConfig::default(),
    )
    .unwrap();
    let meta = WorldMeta {
        spawn: Some([12, i64::from(FLOOR), 9]),
        ..WorldMeta::default()
    };
    let mut store = DirStore::create_generational(&dir, blocks.registry(), meta).unwrap();
    store.begin_batch();
    for (pos, chunk) in &terrain(blocks.registry()) {
        store.put(*pos, chunk);
    }
    store.write_state("chests", &trunk_bytes()).unwrap();
    store.flush().unwrap();
    drop(store);

    let mut grants = AuthorityGrants::new();
    let keys = [[31; 32], [32; 32]];
    for (key, id) in keys.iter().zip(1..) {
        for c in chunks() {
            grants.grant(hash_ticket(key), PlayerId(id), 1, c).unwrap();
        }
    }
    let bus = AuthorityService::open(AuthorityConfig::new(&dir, grants)).unwrap();
    let id = Identity::load_or_create(&home.path().join("cert")).unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    let server = rt
        .block_on(Server::bind("127.0.0.1:0".parse().unwrap(), Mode::Tcp, &id))
        .unwrap()
        .with_authority(bus.clone());
    let addr = server.local_addr();
    let task = rt.spawn(server.run());
    let all = keys.map(|ticket| {
        Client::join(RemoteConfig {
            expected_packs: mw_net::PackRequirements::empty(mw_net::ENGINE_VERSION),
            appearance_pack: None,
            addr,
            trust: Trust::Pinned(id.fingerprint()),
            ticket,
            mode: Mode::Tcp,
        })
    });
    let mut s = Stage {
        bus,
        all,
        last: Instant::now(),
        due: Duration::ZERO,
    };
    let idle = FrameInput::default();
    s.run("两个人都进场", idle, |all| {
        all.iter()
            .all(|c| c.ready && c.game.block(CORE).is_some_and(|b| b.0 != 0))
    });
    // 互相看得见，说明服务端已经收到两个人的位置，这时才接受右键。
    s.run("互相看见", idle, |all| {
        all.iter().all(|c| !c.others.is_empty())
    });

    // 右键核心：车出发，人坐上去，地上的方块没了，另一个人也看得见。
    let mid = |p: BlockPos| Vec3::new(p.x as f32 + 0.5, p.y as f32 + 0.5, p.z as f32 + 0.5);
    s.all[0].look_at(mid(CORE));
    s.run("出发", press(0.0, false, true), |all| {
        let clear = |c: &Client| c.game.block(CORE).is_some_and(|b| b.0 == 0);
        all[0].game.driving().is_some() && all.iter().all(|c| c.car().is_some() && clear(c))
    });
    s.wait(idle, 0.5);
    let start = s.all[0].car().unwrap().0;

    // 往北开。人跟着座位，两边画的车差不多在同一处，别人看见司机坐在车上。
    s.wait(press(1.0, false, false), 2.5);
    let [a, b] = [0, 1].map(|i| s.all[i].car().unwrap().0);
    assert!(a.z < start.z - 8.0, "没开起来：{start} 到 {a}");
    assert!(a.distance(b) < 3.0, "两边差太远：{a} 和 {b}");
    assert!(s.all[0].game.player().body.pos.distance(a.as_dvec3()) < 3.0);
    let seen = s.all[1].others[0].pose.aboard.expect("司机在车上");
    let seat = s.all[1].game.deck_point(seen.space, seen.feet).unwrap();
    assert!(seat.distance(b.as_dvec3()) < 3.0, "司机画在车外面");
    assert_eq!(s.all[0].corrected, 0, "开车时被服务端拉回");

    // 开着的时候跳下座位，站在甲板上跟着滑行的车走。
    s.run("下车", press(0.0, true, false), |all| {
        all[0].game.driving().is_none()
    });
    s.run("踩上甲板", idle, |all| all[0].game.on_space().is_some());
    let deck = |s: &Stage| s.all[0].game.on_space().unwrap().1;
    let from = deck(&s);
    s.wait(idle, 1.0);
    assert!(deck(&s).distance(from) < 0.5, "人没跟着车走");
    // 在甲板上往后走几步，服务端认这个位置。
    let (_, turn) = s.all[0].car().unwrap();
    let back = turn * Vec3::Z;
    s.all[0].game.player_mut().look.yaw = back.x.atan2(-back.z);
    s.run("往后走", press(1.0, false, false), |all| {
        all[0].game.on_space().is_some_and(|d| d.1.z > from.z + 0.8)
    });
    s.wait(idle, 0.5);
    let to = deck(&s);
    assert!(to.z > from.z + 0.8, "没走动：{from} 到 {to}");
    let seen = s.all[1].others[0].pose.aboard.expect("人在甲板上");
    assert!(
        Vec3::from(seen.feet).distance(to.as_vec3()) < 0.5,
        "{seen:?} 和 {to}"
    );
    assert!(s.all[0].corrected <= 3, "被拉回 {} 次", s.all[0].corrected);

    // 停稳后挖掉车尾甲板上的一块木板再放回去：自己马上看得到，另一个人随后也看得到。
    s.wait(idle, 1.5);
    let whole = s.all[1].cells();
    let (at, turn) = s.all[0].car().unwrap();
    let plank = Vec3::new(1.5, 0.5, 3.5);
    s.all[0].look_at(at + turn * plank);
    let dig = FrameInput {
        attack_held: true,
        ..idle
    };
    s.run("挖掉一块", dig, |all| all[0].cells() < whole);
    s.run("另一个人看见少了一块", idle, |all| {
        all[1].cells() == whole - 1
    });
    // 挖下的木板先落在甲板上，过了拾取冷却捡进背包，再放回原处。
    s.wait(idle, 1.0);
    let drop_id = s.all[0].drop.expect("挖下来的东西落在甲板上");
    let bag = s.all[0].inventory;
    s.all[0].session.send(SessionCmd::Pickup { drop_id });
    s.run("捡起木板", idle, |all| all[0].inventory > bag);
    s.all[0].hold("plank");
    s.all[0].look_at(at + turn * Vec3::new(1.5, -0.05, 3.5));
    s.run("放上一块", press(0.0, false, true), |all| {
        all.iter().all(|c| c.cells() == whole)
    });
    s.wait(idle, 2.5);
    let planks = s.all[0].game.registry().lookup("base:planks");
    for c in &s.all {
        let put = c
            .game
            .space_block(c.game.vehicles()[0], BlockPos::new(1, 0, 3));
        assert_eq!((c.cells(), put), (whole, planks));
    }

    // 出发时箱子跟着上了车：右键打开，里面的东西还在，拿走的也算数。
    let trunk = Vec3::from(TRUNK.map(|v| v as f32 + 0.5));
    let (at, turn) = s.all[0].car().unwrap();
    s.all[0].look_at(at + turn * trunk);
    s.wait(idle, 0.1);
    s.run("打开车上的箱子", press(0.0, false, true), |all| {
        all[0].opened.is_some()
    });
    s.wait(idle, 0.5);
    assert_eq!(s.all[0].inside(), 8);
    s.all[0].take(3);
    s.wait(idle, 0.5);
    let spot = s.all[0].opened.unwrap();
    s.all[0].session.query_chest([spot.x, spot.y, spot.z]);
    s.wait(idle, 0.5);
    assert_eq!(s.all[0].inside(), 5);

    // 粉碎机也跟着上了车：右键问服务端，服务端认得车上的位置，不当成越权。
    let mill = Vec3::from(MILL.map(|v| v as f32 + 0.5));
    let (at, turn) = s.all[0].car().unwrap();
    s.all[0].look_at(at + turn * mill);
    s.wait(idle, 0.1);
    s.run("打开车上的机器", press(0.0, false, true), |all| {
        all[0].machine.is_some_and(|at| all[0].game.is_aboard(at))
    });

    // 停稳后潜行右键核心：放回地上，两边都看得到方块，车没了。
    s.wait(idle, 1.5);
    let core = s.all[0].car().unwrap();
    s.all[0].look_at(core.0 + core.1 * Vec3::splat(0.5));
    s.wait(idle, 0.1);
    s.run("停车", press(0.0, true, true), |all| {
        all.iter().all(|c| c.car().is_none())
    });
    s.wait(idle, 1.0);
    let at = core.0.round().as_ivec3();
    let near = |c: &Client| {
        let middle = c.game.registry().lookup("base:vehicle_core").unwrap();
        let around = (-3..=3).flat_map(|x| (-3..=3).map(move |z| (x, z)));
        around
            .flat_map(|(x, z)| (-2..=2).map(move |y| BlockPos::new(at.x + x, at.y + y, at.z + z)))
            .filter_map(|p| c.game.block(p))
            .any(|b| (middle.0..middle.0 + 4).contains(&b.0))
    };
    assert!(s.all.iter().all(near), "核心没回到地上");
    for c in &s.all {
        c.session.disconnect();
    }
    task.abort();
}
