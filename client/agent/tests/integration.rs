//! 无头代理宿主集成测试：覆盖状态字段、移动、挖掘拾取、放置与结构化动作、确定性以及中文报错。

use mw_agent::{handle, OpenOptions, Session};
use serde_json::{json, Value};

fn open_flat() -> Session {
    let opts = OpenOptions {
        seed: Some(7),
        trial: None,
        creative: false,
        dir: None,
        flat: true,
    };
    Session::open(&opts).expect("应能无窗口打开超平坦世界")
}

fn ok(s: &mut Session, req: Value) -> Value {
    let r = handle(s, &req);
    assert_eq!(r["ok"], json!(true), "请求 {req} 失败：{r}");
    r
}

#[test]
fn state_has_required_fields() {
    let mut s = open_flat();
    let st = ok(&mut s, json!({"cmd": "agent.state"}));
    assert_eq!(st["mode"], "survival");
    assert_eq!(st["screen"], "playing");
    assert!(st["player"]["pos"].as_array().is_some_and(|a| a.len() == 3));
    for k in [
        "yaw",
        "pitch",
        "health",
        "max_health",
        "hunger",
        "oxygen",
        "on_ground",
        "flying",
        "dimension",
    ] {
        assert!(st["player"].get(k).is_some(), "缺少 player.{k}");
    }
    assert!(st["held"].is_object());
    assert!(st.get("target").is_some());
    assert!(st["game_time_ms"].is_u64());
    assert!(st["day_time"].is_u64());
    assert!(st["weather"].is_string());
}

#[test]
fn act_forward_moves_player() {
    let mut s = open_flat();
    ok(&mut s, json!({"cmd": "agent.wait", "seconds": 0.5}));
    let before = ok(&mut s, json!({"cmd": "agent.state"}));
    let p0 = before["player"]["pos"].as_array().unwrap();
    let (x0, z0) = (p0[0].as_f64().unwrap(), p0[2].as_f64().unwrap());

    ok(
        &mut s,
        json!({"cmd": "agent.act", "forward": true, "seconds": 1.0}),
    );
    let after = ok(&mut s, json!({"cmd": "agent.state"}));
    let p1 = after["player"]["pos"].as_array().unwrap();
    let (x1, z1) = (p1[0].as_f64().unwrap(), p1[2].as_f64().unwrap());
    let dist = ((x1 - x0).powi(2) + (z1 - z0).powi(2)).sqrt();
    assert!(dist > 1.0, "向前走 1 秒后位置几乎没变：{dist}");
}

#[test]
fn mine_block_below_adds_item_to_inventory() {
    let mut s = open_flat();
    ok(&mut s, json!({"cmd": "agent.wait", "seconds": 0.5}));
    // 朝脚下看，挖脚下的方块，再稍等让掉落物进入背包。
    let st = ok(&mut s, json!({"cmd": "agent.state"}));
    let p = st["player"]["pos"].as_array().unwrap();
    let (x, y, z) = (
        p[0].as_f64().unwrap(),
        p[1].as_f64().unwrap() - 0.5,
        p[2].as_f64().unwrap(),
    );
    ok(&mut s, json!({"cmd": "agent.look", "at": [x, y, z]}));
    ok(
        &mut s,
        json!({"cmd": "agent.act", "attack": true, "seconds": 3.0}),
    );
    ok(&mut s, json!({"cmd": "agent.wait", "seconds": 0.5}));
    let inv = ok(&mut s, json!({"cmd": "agent.inventory"}));
    let slots = inv["slots"].as_array().unwrap();
    assert!(!slots.is_empty(), "挖掉脚下方块后背包应收到掉落物：{inv}");
}

#[test]
fn place_and_action_move_items() {
    let mut s = open_flat();
    ok(&mut s, json!({"cmd": "agent.wait", "seconds": 0.5}));
    ok(
        &mut s,
        json!({"cmd": "agent.command", "text": "/give dirt 16"}),
    );
    let inv0 = ok(&mut s, json!({"cmd": "agent.inventory"}));
    let dirt_slot = inv0["slots"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["item"] == "dirt")
        .expect("背包里应有 dirt")["slot"]
        .as_u64()
        .unwrap();

    // 通过 agent.action 把 dirt 从原槽移到另一个空槽（点选拾起 -> 点选放下）。
    let target_slot = if dirt_slot == 0 { 1 } else { 0 };
    ok(
        &mut s,
        json!({"cmd": "agent.action", "type": "inv", "kind": 0, "slot": dirt_slot}),
    );
    ok(
        &mut s,
        json!({"cmd": "agent.action", "type": "inv", "kind": 0, "slot": target_slot}),
    );
    let inv1 = ok(&mut s, json!({"cmd": "agent.inventory"}));
    assert!(
        inv1["slots"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["slot"] == json!(target_slot) && e["item"] == "dirt"),
        "应已将 dirt 移至槽位 {target_slot}：{inv1}"
    );

    // 选中该槽并在前方地面放置一块。
    ok(
        &mut s,
        json!({"cmd": "agent.act", "slot": target_slot, "seconds": 0.05}),
    );
    let st = ok(&mut s, json!({"cmd": "agent.state"}));
    let p = st["player"]["pos"].as_array().unwrap();
    let (x, y, z) = (
        p[0].as_f64().unwrap(),
        p[1].as_f64().unwrap().floor() - 0.1,
        p[2].as_f64().unwrap() - 2.0,
    );
    ok(&mut s, json!({"cmd": "agent.look", "at": [x, y, z]}));
    ok(
        &mut s,
        json!({"cmd": "agent.act", "use": true, "seconds": 0.15}),
    );
    let inv2 = ok(&mut s, json!({"cmd": "agent.inventory"}));
    let after_count: u64 = inv2["slots"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["item"] == "dirt")
        .filter_map(|e| e["count"].as_u64())
        .sum();
    assert!(after_count < 16, "放置后 dirt 数量应减少：{inv2}");
}

#[test]
fn deterministic_replay_matches_state_and_inventory() {
    let script = vec![
        json!({"cmd": "agent.wait", "seconds": 0.5}),
        json!({"cmd": "agent.command", "text": "/give dirt 8"}),
        json!({"cmd": "agent.look", "yaw": 0.4, "pitch": -0.3}),
        json!({"cmd": "agent.act", "forward": true, "sprint": true, "seconds": 1.0}),
        json!({"cmd": "agent.act", "jump": true, "left": true, "seconds": 0.5}),
        json!({"cmd": "agent.wait", "seconds": 0.5}),
    ];
    let run = || {
        let mut s = open_flat();
        for req in &script {
            ok(&mut s, req.clone());
        }
        (
            ok(&mut s, json!({"cmd": "agent.state"})),
            ok(&mut s, json!({"cmd": "agent.inventory"})),
        )
    };
    let (st1, inv1) = run();
    let (st2, inv2) = run();
    assert_eq!(st1, st2, "相同命令序列的 state 必须完全一致");
    assert_eq!(inv1, inv2, "相同命令序列的 inventory 必须完全一致");
}

#[test]
fn unknown_command_and_bad_params_return_chinese_errors() {
    let mut s = open_flat();
    let r1 = handle(&mut s, &json!({"cmd": "agent.nope"}));
    assert_eq!(r1["ok"], json!(false));
    assert!(r1["error"].as_str().is_some_and(|e| e.contains("未知")));

    let r2 = handle(&mut s, &json!({"cmd": "agent.wait"}));
    assert_eq!(r2["ok"], json!(false));
    assert!(r2["error"].as_str().is_some_and(|e| e.contains("缺少")));

    let r3 = handle(
        &mut s,
        &json!({"cmd": "agent.blocks", "center": [0, 0, 0], "radius": 99}),
    );
    assert_eq!(r3["ok"], json!(false));
    assert!(r3["error"].as_str().is_some_and(|e| e.contains("radius")));
}

#[test]
fn extended_state_inventory_scene_tools_and_commands() {
    let mut s = open_flat();
    let st = ok(&mut s, json!({"cmd": "agent.state"}));
    for key in [
        "vel",
        "max_oxygen",
        "burning",
        "dead",
        "max_hunger",
        "saturation",
        "eating",
        "in_liquid",
        "head_in_liquid",
        "head_in_lava",
        "sprinting",
        "crouching",
    ] {
        assert!(st["player"].get(key).is_some(), "缺少 player.{key}: {st}");
    }
    assert!(st.get("target_actor").is_some());

    let inv = ok(&mut s, json!({"cmd": "agent.inventory"}));
    for key in ["offhand", "trinkets", "back", "upgrades"] {
        assert!(inv[key].is_array(), "缺少 inventory.{key}: {inv}");
    }

    let trials = ok(&mut s, json!({"cmd": "agent.trials"}));
    assert!(
        trials["trials"].as_array().is_some_and(|a| !a.is_empty()),
        "应列出内置试玩场景"
    );

    let p = st["player"]["pos"].as_array().unwrap();
    let (bx, by, bz) = (
        p[0].as_f64().unwrap().floor() as i32,
        p[1].as_f64().unwrap().floor() as i32,
        p[2].as_f64().unwrap().floor() as i32 - 3,
    );
    let set = ok(
        &mut s,
        json!({"cmd": "agent.set_blocks", "min": [bx, by, bz], "max": [bx + 1, by, bz + 1], "block": "stone"}),
    );
    assert_eq!(set["placed"], 4);

    let spawned = ok(
        &mut s,
        json!({"cmd": "agent.spawn_actor", "kind": "base:wanderer", "ahead": 3.0}),
    );
    let aid = spawned["id"].as_u64().unwrap();
    let actors = ok(&mut s, json!({"cmd": "agent.actors", "radius": 16}));
    assert!(actors["actors"]
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a["id"] == aid));

    let drops = ok(&mut s, json!({"cmd": "agent.drops", "radius": 16}));
    assert!(drops["drops"].is_array());

    assert!(
        ok(&mut s, json!({"cmd": "agent.command", "text": "/diet"}))["lines"][0]
            .as_str()
            .unwrap()
            .contains("饱食")
    );
    assert!(ok(
        &mut s,
        json!({"cmd": "agent.command", "text": "/gravity 32"})
    )["lines"][0]
        .as_str()
        .unwrap()
        .contains("32"));
    assert!(ok(
        &mut s,
        json!({"cmd": "agent.command", "text": "/spawnpoint"})
    )["lines"][0]
        .as_str()
        .unwrap()
        .contains("重生点"));
    assert!(
        ok(
            &mut s,
            json!({"cmd": "agent.command", "text": "/cheats on"})
        )["ok"]
            == true
    );
    let _ = ok(
        &mut s,
        json!({"cmd": "agent.act", "pick": true, "seconds": 0.0}),
    );
    let evs = ok(&mut s, json!({"cmd": "agent.events", "since": 0}));
    assert!(evs["events"].is_array());
}
