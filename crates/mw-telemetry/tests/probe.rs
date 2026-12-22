use mw_telemetry::{probe, GpuInfo, Level, Telemetry};
use serde_json::json;
use std::io::{BufRead, BufReader, Write};

fn fed() -> Telemetry {
    // 用确定的帧时间，不依赖睡眠精度：119 帧 1 毫秒，第 61 帧 90 毫秒。
    let t = Telemetry::new(512, 64);
    for i in 0..120u64 {
        let (dt, mesh) = if i == 60 {
            (90_000, 80_000)
        } else {
            (1_000, 2_000)
        };
        t.record_frame(dt, &[("mesh", mesh), ("draw", 1_000)]);
    }
    t
}

#[test]
fn stats_hitch_and_breakdown() {
    let t = fed();
    let s = t.stats(0);
    assert_eq!(s.count, 120);
    assert!(s.max_ms >= 90.0 && s.p50_ms < 20.0);
    let h = probe::handle(&t, &json!({"cmd": "hitches"}));
    let list = h["hitches"].as_array().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["worst_span"], "mesh");
    let sp = probe::handle(&t, &json!({"cmd": "spans"}));
    assert_eq!(sp["window"][0]["span"], "mesh");
    let d = probe::handle(&t, &json!({"cmd": "diagnose"}));
    assert!(d["findings"].as_array().unwrap().len() >= 2);
}

#[test]
fn logs_filter_and_system() {
    let t = Telemetry::new(32, 3);
    for i in 0..5 {
        t.log(
            if i % 2 == 0 {
                Level::Info
            } else {
                Level::Error
            },
            "world",
            &format!("m{i}"),
        );
    }
    let r = probe::handle(&t, &json!({"cmd": "logs", "level": "error"}));
    assert_eq!(r["logs"].as_array().unwrap().len(), 1);
    assert_eq!(r["dropped"], 2);
    let inc = probe::handle(&t, &json!({"cmd": "logs", "since": 4}));
    assert_eq!(inc["logs"][0]["seq"], 5);
    t.set_gpu(GpuInfo {
        name: "Test GPU".into(),
        backend: "vulkan".into(),
        ..Default::default()
    });
    let i = probe::handle(&t, &json!({"cmd": "info"}));
    assert_eq!(i["system"]["gpu"]["name"], "Test GPU");
    assert!(i["system"]["cpu"]["logical"].as_u64().unwrap() >= 1);
    assert_eq!(probe::handle(&t, &json!({"cmd": "x"}))["ok"], false);
}

#[test]
fn asking_for_a_trace_without_recording_says_why() {
    let r = probe::handle(&fed(), &json!({"cmd": "trace"}));
    assert_eq!(r["ok"], false);
    assert!(r["error"].as_str().is_some_and(|e| !e.is_empty()));
}

#[test]
fn tcp_requires_token() {
    let t = fed();
    let dir = std::env::temp_dir().join(format!("mw-probe-test-{}", std::process::id()));
    let p = probe::Probe::start(t, 0, &dir).unwrap();
    let ep: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("endpoint.json")).unwrap()).unwrap();
    let mut c = std::net::TcpStream::connect(p.addr).unwrap();
    let mut r = BufReader::new(c.try_clone().unwrap());
    let mut ask = |req: serde_json::Value| {
        writeln!(c, "{req}").unwrap();
        let mut s = String::new();
        r.read_line(&mut s).unwrap();
        serde_json::from_str::<serde_json::Value>(&s).unwrap()
    };
    assert_eq!(ask(json!({"cmd": "ping"}))["ok"], false);
    assert_eq!(
        ask(json!({"cmd": "ping", "token": ep["token"]}))["ok"],
        true
    );
    drop(p);
    assert!(!dir.join("endpoint.json").exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn thread_stat_parsing() {
    use mw_telemetry::threads::parse_stat;
    let line = "42 (mw (render) x) S 1 2 3 4 5 6 7 8 9 10 250 50 0 0 20 0 1";
    assert_eq!(parse_stat(line), Some(("mw (render) x".into(), 300)));
    assert_eq!(parse_stat("garbage"), None);
}

#[test]
fn threads_report_busy_thread() {
    let t = Telemetry::new(16, 4);
    t.sample_threads();
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let s2 = stop.clone();
    let h = std::thread::Builder::new()
        .name("burner".into())
        .spawn(move || {
            while !s2.load(std::sync::atomic::Ordering::Relaxed) {
                std::hint::black_box(1u64.wrapping_mul(3));
            }
        })
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(400));
    t.sample_threads();
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    h.join().unwrap();
    let r = probe::handle(&t, &json!({"cmd": "threads"}));
    let list = r["cpu"]["threads"].as_array().unwrap();
    let burner = list.iter().find(|x| x["name"] == "burner").unwrap();
    assert!(burner["cpu_percent"].as_f64().unwrap() > 15.0, "{burner}");
}

#[test]
fn hotspots_command_toggles_and_ranks() {
    use mw_telemetry::hotspot::{Batch, RegionKey};
    let t = Telemetry::new(16, 16);
    let off = probe::handle(&t, &json!({"cmd": "hotspots"}));
    assert_eq!(off["enabled"], false);
    let on = probe::handle(
        &t,
        &json!({"cmd": "hotspots", "enable": true, "sample_every": 1, "reset": true}),
    );
    assert_eq!(
        (on["enabled"].clone(), on["sample_every"].clone()),
        (true.into(), 1.into())
    );
    assert!(t.hotspots().begin_tick());
    t.hotspots().system("base:power", 5_000_000, 3);
    let mut b = Batch::default();
    b.site(
        "base:mill",
        RegionKey {
            x: 1,
            z: -1,
            shift: 2,
        },
        (70, 4, -20),
        9_000,
    );
    t.hotspots().flush(b);
    let r = probe::handle(&t, &json!({"cmd": "hotspots", "top": 1}));
    assert_eq!(r["systems"][0]["system"], "base:power");
    assert_eq!(r["systems"][0]["work"], 3);
    assert_eq!(r["sites"][0]["pos"], json!([70, 4, -20]));
    assert_eq!(r["regions"][0]["block_min"], json!([64, -64]));
}
