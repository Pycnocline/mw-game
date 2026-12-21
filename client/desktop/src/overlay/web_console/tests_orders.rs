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
    for _ in 0..60 {
        game.frame(&FrameInput::default(), 1. / 60.);
    }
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
    for _ in 0..60 {
        game.frame(&FrameInput::default(), 1. / 60.);
    }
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
