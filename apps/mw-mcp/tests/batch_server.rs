//! `mw_batch` 与 `mw_launch server`（参数构造与可执行文件查找）单元测试。

use mw_mcp::batch::run;
use mw_mcp::launch::Manager;
use mw_mcp::server::{build_server_plan, resolve_server_binary};
use serde_json::json;

#[test]
fn batch_runs_steps_rejects_nesting_and_stops_on_error() {
    let mut mgr = Manager::new();
    let ok = run(
        &mut mgr,
        &json!({
            "steps": [
                {"tool": "mw_targets"},
                {"tool": "mw_targets"}
            ]
        }),
    );
    let val = ok.value.unwrap();
    assert_eq!(val["ok"], true);
    assert_eq!(val["completed"], 2);
    assert_eq!(val["stopped"], false);

    let nested = run(
        &mut mgr,
        &json!({
            "steps": [
                {"tool": "mw_batch", "args": {"steps": []}},
                {"tool": "mw_targets"}
            ]
        }),
    );
    let nv = nested.value.unwrap();
    assert_eq!(nv["ok"], false);
    assert_eq!(nv["completed"], 1);
    assert_eq!(nv["stopped"], true);

    let cont = run(
        &mut mgr,
        &json!({
            "stop_on_error": false,
            "steps": [
                {"tool": "mw_unknown_tool"},
                {"tool": "mw_targets"}
            ]
        }),
    );
    let cv = cont.value.unwrap();
    assert_eq!(cv["ok"], false);
    assert_eq!(cv["completed"], 2);
    assert_eq!(cv["stopped"], false);
    assert_eq!(cv["results"][1]["ok"], true);
}

#[test]
fn server_binary_and_launch_plan_cover_start_and_host() {
    let root = std::env::temp_dir().join(format!("mw-mcp-srv-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dbg = root.join("network/target/debug/mw-network");
    std::fs::create_dir_all(dbg.parent().unwrap()).unwrap();
    std::fs::write(&dbg, b"").unwrap();
    assert_eq!(
        resolve_server_binary(None, None, &root, ""),
        Some(dbg.clone())
    );
    let stop = root.join("stop");
    let (start_args, cfg) = build_server_plan(
        &root,
        "127.0.0.1:28099",
        &stop,
        &json!({"invite": "abc", "admin": "alice"}),
    );
    assert_eq!(start_args[0], "start");
    let text = cfg.unwrap();
    assert!(text.contains("listen = 127.0.0.1:28099"));
    assert!(text.contains("invite = abc"));
    assert!(text.contains("admin = alice"));

    let (host_args, host_cfg) = build_server_plan(
        &root,
        "127.0.0.1:28100",
        &stop,
        &json!({"world": "/tmp/w", "view": 6}),
    );
    assert!(host_cfg.is_none());
    assert_eq!(host_args[0], "host");
    assert!(host_args.contains(&"--stop-file".to_string()));
    assert!(host_args.contains(&"6".to_string()));
    let _ = std::fs::remove_dir_all(&root);
}
