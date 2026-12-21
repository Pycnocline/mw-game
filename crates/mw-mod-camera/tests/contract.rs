//! 探头站点的契约：设置、断电、破坏回执与存档。期望值手算。

use mw_mod_camera::{
    encode_spec, parse_spec, Camera, CameraModule, CameraSnapshot, Lost, Spec, CAMERA_BLOCK,
    CAMERA_ID, NAME_MAX,
};
use mw_runtime::sites::Site;
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, WorldConfig};

fn world() -> mw_runtime::World {
    let mut set = ModuleSet::new();
    set.add(CameraModule);
    set.build(WorldConfig::default()).expect("装配")
}

fn send(w: &mut mw_runtime::World, op: u64, text: &str) -> Result<Vec<u8>, String> {
    let rev = w.revision(CAMERA_ID).unwrap();
    w.submit(RawCmd {
        player: 1,
        op,
        expected_revision: rev,
        target: CAMERA_ID.into(),
        payload: text.as_bytes().to_vec(),
    })
    .map(|r| r.output)
    .map_err(|e| format!("{e:?}"))
}

fn view(w: &mw_runtime::World, x: i32) -> Option<mw_mod_camera::CameraView> {
    let (_, s) = w.snapshot::<CameraSnapshot>()?;
    s.get(&mw_runtime::BlockPos::new(x, 0, 0))
        .map(|v| (**v).clone())
}

#[test]
fn place_defaults_and_bad_arguments() {
    let c = Camera::place(&[]).unwrap();
    let v = c.view();
    // 默认朝北（0）、16 格、没电、没名字。
    assert_eq!(
        (v.facing, v.range, v.powered, v.name.as_str()),
        (0, 16, false, "")
    );
    assert!(Camera::place(&["6"]).is_err());
    assert!(Camera::place(&["1", "10"]).is_err());
    assert!(Camera::place(&["1", "8", "x"]).is_err());
    assert_eq!(Camera::place(&["3", "32"]).unwrap().view().range, 32);
}

#[test]
fn spec_round_trips_and_rejects_bad_fields() {
    let s = Spec {
        facing: Some(2),
        range: Some(32),
        name: Some("东门 入口,二".into()),
    };
    let text = encode_spec(&s);
    assert_eq!(text, "camera:facing=2,range=32,name=东门 入口,二");
    assert_eq!(parse_spec(&text), Some(Ok(s)));
    assert_eq!(parse_spec("filter:iron"), None);
    for bad in [
        "camera:facing=6",
        "camera:range=12",
        "camera:zoom=1",
        "camera:facing",
        "camera:name=",
    ] {
        assert!(matches!(parse_spec(bad), Some(Err(_))), "{bad}");
    }
    let long = format!("camera:name={}", "长".repeat(NAME_MAX + 1));
    assert!(matches!(parse_spec(&long), Some(Err(_))));
}

#[test]
fn config_applies_only_given_fields_and_is_atomic() {
    let mut c = Camera::place(&["1", "8"]).unwrap();
    c.edit("config", &["camera:range=32"]).unwrap();
    assert_eq!((c.view().facing, c.view().range), (1, 32));
    c.edit("config", &["camera:name=东门", "入口"]).unwrap();
    assert_eq!(c.view().name, "东门 入口");
    let before = c.clone();
    assert!(c.edit("config", &["camera:facing=3,range=9"]).is_err());
    assert_eq!(c, before);
}

#[test]
fn losing_power_keeps_the_last_live_moment() {
    let mut c = Camera::place(&[]).unwrap();
    c.edit("power", &["1", "5000"]).unwrap();
    c.edit("power", &["1", "9000"]).unwrap();
    c.edit("power", &["0", "12000"]).unwrap();
    let v = c.view();
    // 最后有电的时刻是 9000，不是断电命令到达的 12000。
    assert!(!v.powered);
    assert_eq!(v.last_on_ms, 9000);
    assert!(c.edit("power", &["1", "8000"]).is_err());
    assert!(c.edit("power", &["2", "13000"]).is_err());
}

#[test]
fn draw_grows_with_range() {
    let draw = |r: &str| Camera::place(&["0", r]).unwrap().draw_milli();
    assert_eq!((draw("8"), draw("16"), draw("32")), (2_000, 4_000, 8_000));
}

#[test]
fn destroyed_probe_leaves_a_receipt_with_name_and_range() {
    let mut w = world();
    send(&mut w, 1, "place 1 0 0 2 8").unwrap();
    send(&mut w, 2, "config 1 0 0 camera:name=仓库后门").unwrap();
    let receipt = send(&mut w, 3, "dismantle 1 0 0").unwrap();
    assert_eq!(
        Lost::decode(&receipt),
        Some(Lost {
            name: "仓库后门".into(),
            range: 8
        })
    );
    assert!(view(&w, 1).is_none());
    assert_eq!(Lost::decode(b"other"), None);
}

#[test]
fn state_survives_save_and_load() {
    let mut w = world();
    send(&mut w, 1, "place 1 0 0 3 32").unwrap();
    send(&mut w, 2, "config 1 0 0 camera:name=屋顶").unwrap();
    send(&mut w, 3, "power 1 0 0 1 4000").unwrap();
    send(&mut w, 4, "place 2 0 0").unwrap();
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut back = world();
    back.load(&mut store).unwrap();
    let v = view(&back, 1).unwrap();
    assert_eq!(
        (v.facing, v.range, v.name.as_str(), v.powered, v.last_on_ms),
        (3, 32, "屋顶", true, 4000)
    );
    assert_eq!(view(&back, 2).unwrap().range, 16);
    assert!(Camera::decode(&[9; 11]).is_err());
    assert_eq!(CAMERA_BLOCK, "base:camera_probe");
}
