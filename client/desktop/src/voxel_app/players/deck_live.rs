//! 两个真实客户端连一台真实服务端：两边都看到熔星炉的环，一人走上去，另一人看着他跟着环转；
//! 他在环上挖一格、补上、再挖开，另一人看得到，服务端没存盘就重开也还在。
mod plant;
mod rig;
mod trunk;

use super::*;
use mw_net::Mode;
use mw_network::authority::{hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService};
use mw_network::{identity::Identity, Server};
use mw_player::{FrameInput, MoveInput};
use mw_world::{BlockId, ChunkPos, AIR};
use rig::{area, build, Client, DT};
use std::path::Path;

/// 两边一起按真实时间推进，直到 `done`。
fn run(
    pair: &mut [Client; 2],
    what: &str,
    seconds: u64,
    input: impl Fn(&mut Client) -> FrameInput,
    mut done: impl FnMut(&mut [Client; 2]) -> bool,
) {
    let end = Instant::now() + Duration::from_secs(seconds);
    while !done(pair) {
        let state = pair.each_ref().map(|c| {
            let me = c.game.player();
            (me.body.pos, c.game.deck_pose(), c.corrections)
        });
        assert!(Instant::now() < end, "等不到：{what}；{state:?}");
        let next = Instant::now() + Duration::from_secs_f32(DT);
        let walk = input(&mut pair[0]);
        pair[0].frame(&walk);
        pair[1].frame(&FrameInput::default());
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
    }
}

fn still(_: &mut Client) -> FrameInput {
    FrameInput::default()
}

/// 一台真实服务端。
struct Host {
    auth: std::sync::Arc<AuthorityService>,
    rt: tokio::runtime::Runtime,
    addr: std::net::SocketAddr,
    id: Identity,
}

impl Host {
    fn open(home: &Path) -> Self {
        let mut access = String::from("revision 1\nallow 1 give\nallow 1 tp\n");
        for me in [1, 2] {
            let ticket = hash_ticket(&[me; 32]).map(|b| format!("{b:02x}")).concat();
            for ChunkPos { x, y, z } in area() {
                access.push_str(&format!("{ticket} {me} 1 {x} {y} {z}\n"));
            }
        }
        let list = home.join("access");
        std::fs::write(&list, access).unwrap();
        let grants = AuthorityGrants::from_access_file(&list).unwrap().1;
        let cfg = AuthorityConfig::from_saved(home.join("save"), grants);
        let auth = AuthorityService::open(cfg).unwrap();
        let id = Identity::load_or_create(&home.join("id")).unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        let bind = Server::bind("127.0.0.1:0".parse().unwrap(), Mode::Tcp, &id);
        let server = rt.block_on(bind).unwrap().with_authority(auth.clone());
        let addr = server.local_addr();
        rt.spawn(server.run());
        let inside = rt.enter();
        auth.spawn_ticker(Duration::from_millis(50));
        drop(inside);
        Self { auth, rt, addr, id }
    }

    /// 两个人进服，都看到环。
    fn join(&self) -> [Client; 2] {
        let mut pair = [1, 2].map(|me| Client::join(&self.auth, self.addr, &self.id, me));
        run(&mut pair, "两边都看到环", 120, still, |pair| {
            pair.iter()
                .all(|c| c.game.remote_ready() && c.game.ring_landing().is_some())
        });
        pair
    }
}

#[test]
fn two_players_walk_and_build_on_the_turning_ring() {
    let home = tempfile::tempdir().unwrap();
    let save = home.path().join("save");
    build(&save);
    let host = Host::open(home.path());
    let mut pair = host.join();

    // 一直朝北走，踏上环为止。
    let north = |c: &mut Client| {
        c.game.player_mut().look.yaw = 0.0;
        FrameInput {
            movement: MoveInput {
                forward: 1.0,
                ..Default::default()
            },
            ..Default::default()
        }
    };
    run(&mut pair, "走上环", 60, north, |pair| {
        pair[0].game.deck_pose().is_some()
    });

    // 站着不动十秒：一直在环上，环带着人走，服务端没有往回拉。
    let first = pair[0].game.player().body.pos;
    let before = pair[0].corrections;
    let start = Instant::now();
    let mut worst = 0.0f32;
    let (mut seen, mut frames) = (0, 0);
    run(&mut pair, "站着", 30, still, |pair| {
        assert!(pair[0].game.deck_pose().is_some(), "从环上掉下来了");
        let on = pair[0].game.deck_pose().unwrap();
        let there = pair[0]
            .game
            .deck_point(on.space, on.feet)
            .unwrap()
            .as_vec3();
        let eye = pair[1].game.player().camera().eye.as_vec3();
        let (shown, _) = pair[1].peers.visible(&pair[1].game, eye);
        if start.elapsed() > Duration::from_secs(3) {
            frames += 1;
            if let Some(him) = shown.iter().find(|a| a.id == 1) {
                seen += 1;
                worst = worst.max(him.feet.distance(there));
            }
        }
        start.elapsed() > Duration::from_secs(10)
    });
    // 按比例算，慢机器帧数少也一样。
    assert!(
        frames > 0 && seen * 10 >= frames * 9,
        "另一人没看到他：{frames} 帧里 {seen} 帧"
    );
    assert!(worst < 0.4, "两边看到的位置差 {worst} 格");
    assert_eq!(pair[0].corrections, before, "站着不动不该被拉回");
    let rode = pair[0].game.player().body.pos.distance(first);
    assert!(rode > 8.0, "十秒只被带走 {rode} 格");
    eprintln!("被带走 {rode} 格，两边差 {worst} 格，{frames} 帧里看到 {seen} 帧");

    let (space, at, mill) = dig_and_fill(&mut pair);
    // 不存盘就关服：改动靠日志留下来。
    drop(pair);
    host.rt.shutdown_timeout(Duration::from_secs(10));
    drop(host.auth);
    let host = Host::open(home.path());
    let mut pair = host.join();
    for c in &pair {
        assert_eq!(c.cell(space, at), Some(AIR), "重开后改动没了");
    }
    plant::still_runs(&mut pair, space, &mill);
}

/// 低头挖开身前一格，另一人看到缺口；把挖下的补上，再挖开。返回哪座环、哪一格，
/// 和留在旁边接着转的粉碎机。
fn dig_and_fill(pair: &mut [Client; 2]) -> (u32, BlockPos, plant::Mill) {
    let space = pair[0].game.deck_pose().unwrap().space;
    // 登上来的地方是圆边，不能改，先走到甲板上。
    // 护栏每 32 格里占第 4 到 15 格，登上来正对着哪一段看环转到了哪，先横着挪到缺口前。
    let level = |c: &mut Client| {
        let along = c.game.deck_pose().unwrap().feet[0];
        let off = (24.0 - along + 16.0).rem_euclid(32.0) - 16.0;
        let step = |go: bool| if go { 1.0 } else { 0.0 };
        FrameInput {
            movement: MoveInput {
                forward: step(off.abs() < 1.0),
                right: step(off.abs() > 0.3) * off.signum(),
                ..Default::default()
            },
            ..Default::default()
        }
    };
    // 截面每 40 列里前 21 列是甲板，其余是圆边。
    let deck = |c: &Client| {
        let [_, h, s] = c.game.deck_pose().unwrap().feet;
        (0.0..0.5).contains(&h) && (4.0..17.0).contains(&s.rem_euclid(40.0))
    };
    run(pair, "走上甲板", 60, level, |pair| deck(&pair[0]));
    // 视线压到脚前一两格。
    let tilt = |c: &mut Client| {
        let off = c.game.deck_pose().unwrap().pitch + 1.0;
        FrameInput {
            mouse_delta: glam::Vec2::new(0.0, off * 200.0),
            ..Default::default()
        }
    };
    run(pair, "低头", 20, tilt, |pair| {
        (pair[0].game.deck_pose().unwrap().pitch + 1.0).abs() < 0.05
    });
    let feet = pair[0].game.deck_pose().unwrap().feet;
    let before = scan(&pair[0], space, feet);
    let dig = FrameInput {
        attack_held: true,
        ..Default::default()
    };
    run(
        pair,
        "挖开一格",
        60,
        |_| dig,
        |pair| scan(&pair[0], space, feet) != before,
    );
    let after = scan(&pair[0], space, feet);
    let changed = before.iter().zip(&after).find(|(a, b)| a != b);
    let (&(at, old), &(_, hole)) = changed.unwrap();
    assert!(old != AIR && hole == AIR);
    // 挖下来的掉在缺口里，走过去捡起来再退回原处。补的时候只点一次，不能丢。
    fetch(pair, "挖下的到手", at, |c| c.bag.held().is_some());
    let click = std::cell::Cell::new(true);
    let put = |_: &mut Client| {
        let now = click.replace(false);
        FrameInput {
            use_pressed: now,
            use_held: now,
            ..Default::default()
        }
    };
    run(pair, "补上，另一人也看到", 10, put, |pair| {
        pair.iter().all(|c| c.cell(space, at) == Some(old))
    });
    // 本机先画的过了期限还在，说明服务端认了，也扣了东西。
    wait(pair, 3);
    assert!(pair.iter().all(|c| c.cell(space, at) == Some(old)));
    assert!(pair[0].bag.held().is_none(), "没扣东西");
    trunk::store_and_dig(pair, space, at);
    let open = plant::place_and_dig(pair, space, at);
    // 再挖开，留着缺口等重开。
    run(
        pair,
        "再挖开",
        60,
        |_| dig,
        |pair| pair.iter().all(|c| c.cell(space, at) == Some(AIR)),
    );
    wait(pair, 3);
    assert!(pair.iter().all(|c| c.cell(space, at) == Some(AIR)));
    plant::wide(pair, space);
    let mill = plant::power_up(pair, space, at, open);
    (space, at, mill)
}

/// 走到 `at` 那一格的正中，捡到 `got` 为止，再退回原处。那一格是坑就掉进去捡，再跳出来。
fn fetch(pair: &mut [Client; 2], what: &str, at: BlockPos, got: impl Fn(&mut Client) -> bool) {
    let home = pair[0].game.deck_pose().unwrap().feet;
    let go = |to: [f32; 2], jump: bool| {
        move |c: &mut Client| {
            // 面朝截面坐标变小的一边，右手是沿环坐标变大的一边。
            let feet = c.game.deck_pose().unwrap().feet;
            FrameInput {
                movement: MoveInput {
                    forward: ((feet[2] - to[1]) * 4.0).clamp(-1.0, 1.0),
                    right: ((to[0] - feet[0]) * 4.0).clamp(-1.0, 1.0),
                    // 只在坑里跳：环是斜的，在空中会往低处滑。
                    jump: jump && feet[1] < -0.1,
                    ..Default::default()
                },
                ..Default::default()
            }
        }
    };
    let spot = [at.x, at.z].map(|v| v as f32 + 0.5);
    run(pair, what, 10, go(spot, false), |p| got(&mut p[0]));
    let home = [home[0], home[2]];
    run(pair, "退回原处", 10, go(home, true), |p| {
        let [x, _, z] = p[0].game.deck_pose().unwrap().feet;
        (x - home[0]).hypot(z - home[1]) < 0.1
    });
    run(pair, "站稳", 10, still, |p| {
        p[0].game.player().body.on_ground
    });
}

fn wait(pair: &mut [Client; 2], seconds: u64) {
    let start = Instant::now();
    run(pair, "时间到", seconds + 5, still, |_| {
        start.elapsed() > Duration::from_secs(seconds)
    });
}

/// `feet` 身边的方块。
fn scan(c: &Client, space: u32, feet: [f32; 3]) -> Vec<(BlockPos, BlockId)> {
    let [x, y, z] = feet.map(|v| v.floor() as i32);
    let mut out = Vec::new();
    for dx in -4..=4 {
        for dy in -3..=2 {
            for dz in -4..=4 {
                let at = BlockPos::new(x + dx, y + dy, z + dz);
                out.push((at, c.cell(space, at).unwrap_or(AIR)));
            }
        }
    }
    out
}
