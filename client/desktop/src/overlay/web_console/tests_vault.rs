//! 网页对库网下单走真实的游戏线程：读得到终端和订单，下单、保持库存、撤单都和游戏里一个结果。

use super::tests_orders::place;
use super::*;
use mw_play::{PatternDraft, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};

fn http(addr: SocketAddr, method: &str, path: &str, token: &str, body: &str) -> (String, Value) {
    let auth = match token {
        "" => String::new(),
        t => format!("Authorization: Bearer {t}\r\n"),
    };
    let mut s = TcpStream::connect(addr).unwrap();
    write!(
        s,
        "{method} {path} HTTP/1.1\r\nHost: x\r\n{auth}Content-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    let (head, body) = out.split_once("\r\n\r\n").unwrap();
    (
        head.lines().next().unwrap().to_owned(),
        serde_json::from_str(body).unwrap_or(Value::String(body.to_owned())),
    )
}

fn command(op: u64, cmd: &Value) -> Value {
    json!({"account": 1, "device": 1, "op": op, "scope": {"team": 1, "base": 1},
           "expect": null, "cmd": cmd})
}

/// 盘架、线缆、终端一排，装配台挂在线缆旁，里面一张卡；盘里放好原料。返回终端与产物。
fn build(game: &mut VoxelGame) -> (BlockPos, String) {
    for _ in 0..200 {
        game.frame(&FrameInput::default(), 1. / 60.);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let f = game.player().body.pos;
    let base = BlockPos::new(
        f.x.floor() as i32 + 3,
        f.y.floor() as i32 + 6,
        f.z.floor() as i32,
    );
    let at = |dx: i32, dz: i32| base.offset([dx, 0, dz]);
    let (term, assembler) = (at(3, 0), at(1, 1));
    for (p, name) in [
        (at(0, 0), "base:vault_rack"),
        (at(1, 0), "base:vault_line_light"),
        (at(2, 0), "base:vault_line_light"),
        (term, "base:vault_term"),
        (assembler, "base:vault_assembler"),
    ] {
        let id = game.registry().lookup(name).unwrap();
        place(game, p, id);
    }
    for _ in 0..5 {
        game.frame(&FrameInput::default(), 1. / 60.);
    }
    let disk = mw_play::disk_for("vault_disk_2").unwrap();
    let racks = game.vault().unwrap();
    racks.racks().insert(at(0, 0), 0, disk).unwrap();
    let plank = game.items().id("plank").unwrap().0;
    let mut draft = PatternDraft::default();
    draft.inputs[0] = Some((plank, 1));
    draft.inputs[3] = Some((plank, 1));
    let (out, _) = game.pattern_preview(&draft).expect("木棍配方");
    let (card, _) = game.pattern_write(term, &draft, true).unwrap();
    assert!(game.pattern_insert(assembler, 0, card));
    assert_eq!(game.vault_put_item(term, plank, 64), 64);
    let key = game.items().get(mw_items::ItemId(out)).key.clone();
    (term, key)
}

#[test]
fn the_web_page_orders_from_a_terminal() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open(None, 2026, cfg).unwrap();
    let web = WebConsole::start(0, None).unwrap();
    let (term, stick) = build(&mut game);
    let pos = [term.x, term.y, term.z];
    let code = web.pair_code().unwrap();
    let addr = web.addr;
    let client = std::thread::spawn(move || {
        let body = format!(r#"{{"code":"{code}"}}"#);
        let (_, paired) = http(addr, "POST", "/api/pair", "", &body);
        let token = paired["token"].as_str().unwrap().to_owned();
        let view = |want: &dyn Fn(&Value) -> bool| {
            for _ in 0..100 {
                let (_, v) = http(addr, "GET", "/api/orders", &token, "");
                if want(&v) {
                    return v;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            panic!("下单页没有等到想要的内容");
        };
        let send = |op, cmd: Value| {
            let body = command(op, &cmd).to_string();
            http(addr, "POST", "/api/command", &token, &body)
        };
        let first = view(&|v| !v["terminals"].as_array().unwrap().is_empty());
        let order = send(
            1,
            json!({"type": "PlaceOrder", "terminal": pos, "recipe": stick, "qty": 4, "deadline_ms": null}),
        );
        let listed = view(&|v| !v["terminals"][0]["orders"].as_array().unwrap().is_empty());
        let id = listed["terminals"][0]["orders"][0]["id"].clone();
        let cancel = send(
            2,
            json!({"type": "CancelOrder", "terminal": pos, "order": id}),
        );
        let missing = send(
            3,
            json!({"type": "PlaceOrder", "terminal": pos, "recipe": stick, "qty": 100000, "deadline_ms": null}),
        );
        let keep = json!({"type": "SetTarget", "terminal": pos, "item": stick,
                          "keep_at_least": 8, "keep_at_most": null});
        let asked = send(4, keep.clone());
        let ticket = json!({"ticket": asked.1["ticket"], "envelope": command(4, &keep)});
        let kept = http(
            addr,
            "POST",
            "/api/command/confirm",
            &token,
            &ticket.to_string(),
        );
        (first, order, cancel, missing, asked, kept)
    });
    let t0 = Instant::now();
    while !client.is_finished() && t0.elapsed() < Duration::from_secs(30) {
        game.frame(&FrameInput::default(), 1. / 60.);
        web.run_orders(&mut game);
        std::thread::sleep(Duration::from_millis(5));
    }
    let (first, order, cancel, missing, asked, kept) = client.join().unwrap();
    let terminal = &first["terminals"][0];
    assert_eq!(terminal["at"], json!(pos));
    assert_eq!(terminal["items"].as_array().unwrap().len(), 1, "{terminal}");
    assert!(order.0.contains("200"), "{order:?}");
    assert!(cancel.0.contains("200"), "{cancel:?}");
    assert_eq!(missing.1["reason"], "refused", "{missing:?}");
    assert!(asked.0.contains("202"), "保持库存要先确认：{asked:?}");
    assert!(kept.0.contains("200"), "{kept:?}");
}
