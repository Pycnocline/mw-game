//! 网页下单走真实的游戏线程：请求桌收到订单，不是请求桌的格子被拒绝。

use super::*;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::BlockRegistry;
use std::io::{Read, Write};
use std::net::TcpStream;

fn post(
    addr: std::net::SocketAddr,
    path: &str,
    token: Option<&str>,
    body: &str,
) -> (String, String) {
    let auth = token.map_or(String::new(), |t| format!("Authorization: Bearer {t}\r\n"));
    let mut s = TcpStream::connect(addr).unwrap();
    write!(
        s,
        "POST {path} HTTP/1.1\r\nHost: x\r\n{auth}Content-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    let (head, body) = out.split_once("\r\n\r\n").unwrap();
    (head.lines().next().unwrap().to_owned(), body.to_owned())
}

fn order(op: u64, desk: [i32; 3], item: &str) -> String {
    format!(
        r#"{{"account":1,"device":1,"op":{op},"scope":{{"team":1,"base":1}},"expect":null,"cmd":{{"type":"PlaceOrder","recipe":"{item}","qty":4,"deadline_ms":null,"desk":[{},{},{}]}}}}"#,
        desk[0], desk[1], desk[2]
    )
}

/// 区块在后台线程生成：脚边没加载好时 `set_block` 会落空，固定跑几帧在慢机器上不够。
fn wait_for_spawn(game: &mut VoxelGame) {
    let t0 = Instant::now();
    loop {
        game.frame(&FrameInput::default(), 1. / 60.);
        let p = game.player().body.pos;
        let near = mw_world::BlockPos::new(
            p.x.floor() as i32 + 2,
            p.y.floor() as i32,
            p.z.floor() as i32,
        );
        if game.block(near).is_some() {
            return;
        }
        assert!(t0.elapsed() < Duration::from_secs(30), "spawn never loaded");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn a_web_order_reaches_the_request_desk_and_other_cells_are_refused() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::new(7, cfg).unwrap();
    let web = WebConsole::start(0, None).unwrap();
    wait_for_spawn(&mut game);
    let p = game.player().body.pos;
    let (x, y, z) = (
        p.x.floor() as i32 + 2,
        p.y.floor() as i32,
        p.z.floor() as i32,
    );
    let at = mw_world::BlockPos::new(x, y, z);
    let desk = game.registry().lookup("base:route_desk_block").unwrap();
    game.set_block(at, desk);
    for _ in 0..10 {
        game.frame(&FrameInput::default(), 1. / 60.);
    }
    assert!(game.is_route_desk(at));
    let code = web.pair_code().unwrap();
    let addr = web.addr;
    let client = std::thread::spawn(move || {
        let (_, paired) = post(addr, "/api/pair", None, &format!(r#"{{"code":"{code}"}}"#));
        let token = serde_json::from_str::<Value>(&paired).unwrap()["token"]
            .as_str()
            .unwrap()
            .to_owned();
        let ok = post(
            addr,
            "/api/command",
            Some(&token),
            &order(1, [x, y, z], "copper_dust"),
        );
        let bad = post(
            addr,
            "/api/command",
            Some(&token),
            &order(2, [x + 5, y, z], "copper_dust"),
        );
        let junk = post(
            addr,
            "/api/command",
            Some(&token),
            &order(3, [x, y, z], "a:b"),
        );
        (ok, bad, junk)
    });
    let t0 = Instant::now();
    while !client.is_finished() && t0.elapsed() < Duration::from_secs(10) {
        web.run_orders(&mut game);
        std::thread::sleep(Duration::from_millis(5));
    }
    let (ok, bad, junk) = client.join().unwrap();
    assert!(ok.0.contains("200"), "{ok:?}");
    assert!(bad.1.contains("not_a_desk"), "{bad:?}");
    assert!(junk.1.contains("bad_item"), "{junk:?}");
    let lines = game.pipe_config(at);
    assert!(
        lines.iter().any(|l| l == "route:order:copper_dust:4"),
        "{lines:?}"
    );
}

#[test]
fn a_web_recipe_choice_locks_a_machine_and_auto_releases_it() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::new(7, cfg).unwrap();
    let web = WebConsole::start(0, None).unwrap();
    wait_for_spawn(&mut game);
    let p = game.player().body.pos;
    let (x, y, z) = (
        p.x.floor() as i32 + 2,
        p.y.floor() as i32,
        p.z.floor() as i32,
    );
    let at = mw_world::BlockPos::new(x, y, z);
    let former = game.registry().lookup("base:former_t1").unwrap();
    game.set_block(at, former);
    for _ in 0..10 {
        game.frame(&FrameInput::default(), 1. / 60.);
    }
    let options = game.industry().unwrap().machine_recipe_options(at);
    assert!(options.len() > 1, "the former can make several things");
    let pick = options[options.len() - 1];
    let code = web.pair_code().unwrap();
    let addr = web.addr;
    let cmd = move |op: u64, recipe: String| {
        format!(
            r#"{{"account":1,"device":1,"op":{op},"scope":{{"team":1,"base":1}},"expect":null,"cmd":{{"type":"SetRecipe","at":[{x},{y},{z}],"recipe":{recipe}}}}}"#
        )
    };
    let (_, paired) = {
        let c = code.clone();
        let client = std::thread::spawn(move || {
            post(addr, "/api/pair", None, &format!(r#"{{"code":"{c}"}}"#))
        });
        client.join().unwrap()
    };
    let token = serde_json::from_str::<Value>(&paired).unwrap()["token"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut send = |op: u64, recipe: String| {
        let (token, body) = (token.clone(), cmd(op, recipe));
        let client = std::thread::spawn(move || post(addr, "/api/command", Some(&token), &body));
        let t0 = Instant::now();
        while !client.is_finished() && t0.elapsed() < Duration::from_secs(10) {
            web.run_orders(&mut game);
            std::thread::sleep(Duration::from_millis(5));
        }
        let out = client.join().unwrap();
        (out, game.industry().unwrap().machine_recipe(at))
    };
    let (lock, locked) = send(1, pick.to_string());
    assert!(lock.0.contains("200"), "{lock:?}");
    assert_eq!(locked, Some(pick), "the machine is really locked");
    let (bad, still) = send(2, u32::MAX.to_string());
    assert!(bad.1.contains("recipe_refused"), "{bad:?}");
    assert_eq!(still, Some(pick), "a refused choice changes nothing");
    let (auto, released) = send(3, "null".into());
    assert!(auto.0.contains("200"), "{auto:?}");
    assert_eq!(released, None);
}

#[test]
fn a_web_target_needs_confirming_then_replaces_the_nodes_old_target() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::new(7, cfg).unwrap();
    let web = WebConsole::start(0, None).unwrap();
    wait_for_spawn(&mut game);
    let p = game.player().body.pos;
    let (x, y, z) = (
        p.x.floor() as i32 + 2,
        p.y.floor() as i32,
        p.z.floor() as i32,
    );
    let at = mw_world::BlockPos::new(x, y, z);
    let node = game.registry().lookup("base:route_node").unwrap();
    game.set_block(at, node);
    for _ in 0..10 {
        game.frame(&FrameInput::default(), 1. / 60.);
    }
    let addr = web.addr;
    let code = web.pair_code().unwrap();
    let paired = std::thread::spawn(move || {
        post(addr, "/api/pair", None, &format!(r#"{{"code":"{code}"}}"#)).1
    })
    .join()
    .unwrap();
    let token = serde_json::from_str::<Value>(&paired).unwrap()["token"]
        .as_str()
        .unwrap()
        .to_owned();
    let target = move |op: u64, keep: u32, at: [i32; 3]| {
        format!(
            r#"{{"account":1,"device":1,"op":{op},"scope":{{"team":1,"base":1}},"expect":null,"cmd":{{"type":"SetTarget","item":"copper_dust","keep_at_least":{keep},"keep_at_most":null,"node":[{},{},{}]}}}}"#,
            at[0], at[1], at[2]
        )
    };
    let mut call = |path: &'static str, body: String| {
        let token = token.clone();
        let client = std::thread::spawn(move || post(addr, path, Some(&token), &body));
        let t0 = Instant::now();
        while !client.is_finished() && t0.elapsed() < Duration::from_secs(10) {
            web.run_orders(&mut game);
            std::thread::sleep(Duration::from_millis(5));
        }
        let out = client.join().unwrap();
        (out, game.pipe_config(at))
    };
    // 第一次只发票据，节点上什么都没有。
    let ((head, body), lines) = call("/api/command", target(1, 5, [x, y, z]));
    assert!(head.contains("202"), "{head} {body}");
    assert!(!lines.iter().any(|l| l.contains("maintain")), "{lines:?}");
    let ticket = serde_json::from_str::<Value>(&body).unwrap()["ticket"]
        .as_u64()
        .unwrap();
    let confirm = |op, keep| {
        format!(
            r#"{{"ticket":{ticket},"envelope":{}}}"#,
            target(op, keep, [x, y, z])
        )
    };
    let ((head, body), lines) = call("/api/command/confirm", confirm(1, 5));
    assert!(head.contains("200"), "{head} {body}");
    assert!(
        lines.contains(&"route:add:maintain:copper_dust:5".to_owned()),
        "{lines:?}"
    );
    // 改目标：先拿新票据，确认后旧的维持模块被换掉，不会越攒越多。
    let ((_, body), _) = call("/api/command", target(2, 9, [x, y, z]));
    let ticket2 = serde_json::from_str::<Value>(&body).unwrap()["ticket"]
        .as_u64()
        .unwrap();
    let again = format!(
        r#"{{"ticket":{ticket2},"envelope":{}}}"#,
        target(2, 9, [x, y, z])
    );
    let ((head, body), lines) = call("/api/command/confirm", again);
    assert!(head.contains("200"), "{head} {body}");
    let maintains: Vec<_> = lines.iter().filter(|l| l.contains("maintain")).collect();
    assert_eq!(maintains, ["route:add:maintain:copper_dust:9"], "{lines:?}");
    // 不是调度节点的格子被拒。
    let ((_, body), _) = call("/api/command", target(3, 5, [x + 6, y, z]));
    let t3 = serde_json::from_str::<Value>(&body).unwrap()["ticket"]
        .as_u64()
        .unwrap();
    let bad = format!(
        r#"{{"ticket":{t3},"envelope":{}}}"#,
        target(3, 5, [x + 6, y, z])
    );
    let ((_, body), _) = call("/api/command/confirm", bad);
    assert!(body.contains("not_a_route_node"), "{body}");
}
