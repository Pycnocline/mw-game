//! 录制开关是进程级的，所以整套流程放在一个测试里。

use super::{capture, frame, past, plot, set_recording, Span, Track};
use crate::{zone, Capture, Flight, Kind, Site};
use std::time::{Duration, Instant};

fn inner() {
    zone!("内层", 7);
}

#[test]
fn records_only_while_on_and_saves_a_hitch() {
    static LEVEL: Site = Site::new("水位", "", 0);
    static PASS: Site = Site::new("天空", "", 0);
    inner();
    assert!(capture().threads.is_empty(), "没打开时不应有记录");
    assert_eq!(frame(), None);

    set_recording(true);
    assert_eq!(frame(), None, "第一帧没有起点");
    {
        zone!("外层");
        inner();
        plot(&LEVEL, 2.5);
    }
    std::thread::Builder::new()
        .name("worker".into())
        .spawn(inner)
        .unwrap()
        .join()
        .unwrap();
    {
        let from = Instant::now();
        let _named = Span::named("系统甲");
        past("系统甲", from, Instant::now());
    }
    let mut gpu = Track::new("显卡");
    gpu.push(&PASS, 100, 50);
    let elapsed = frame();
    assert!(elapsed.is_some());

    let c = Capture::decode(&capture().encode()).unwrap();
    let lane = |name: &str| c.threads.iter().find(|t| t.name == name).unwrap();
    let name = |site: u32| c.sites[site as usize].name.as_str();
    let main = &c.threads[0].records;
    let names: Vec<_> = main.iter().map(|r| name(r.site)).collect();
    assert_eq!(names, ["内层", "水位", "外层", "系统甲", "系统甲", "帧"]);
    assert!(main[2].start <= main[0].start && main[0].end <= main[2].end);
    assert_eq!(main[3].site, main[4].site, "同名只登记一次");
    assert_eq!((main[0].arg, main[5].kind), (7, Kind::Frame));
    assert_eq!(f64::from_bits(main[1].arg), 2.5);
    assert_eq!(lane("worker").records.len(), 1);
    let pass = lane("显卡").records[0];
    assert_eq!((pass.start, pass.end), (100, 100), "终点不早于起点");

    let dir = std::env::temp_dir().join(format!("mw-trace-hitch-{}", std::process::id()));
    let mut flight = Flight::new(dir.clone(), 50, 3, vec![("版本".into(), "x".into())]);
    flight.frame(Some(10_000_000));
    for _ in 0..40 {
        flight.frame(Some(60_000_000));
    }
    let file = dir.join("hitch-00001.mwtrace");
    let deadline = Instant::now() + Duration::from_secs(10);
    while !file.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    let saved = Capture::decode(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(saved.meta[1].1, "60.0 毫秒");
    std::fs::remove_dir_all(&dir).unwrap();

    set_recording(false);
    let before = capture().threads[0].records.len();
    inner();
    assert_eq!(capture().threads[0].records.len(), before);
}
