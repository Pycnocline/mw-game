//! 世界环境存档域往返、重开与损坏拒绝测试。

use mw_save::{
    load_all, save_all, DirStore, EnvironmentSave, StateStore, WorldMeta, ENVIRONMENT_DOMAIN,
};
use mw_world::environment::{
    Environment, TimeOfDay, WeatherRegistry, DEFAULT_DAY_MS, WEATHER_CLEAR, WEATHER_THUNDER,
};
use mw_world::Registry;
use std::path::PathBuf;

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mw-env-save-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn create_store(name: &str) -> (DirStore, PathBuf) {
    let dir = temp_dir(name);
    let store = DirStore::create_legacy(
        &dir,
        &Registry::new(),
        WorldMeta {
            seed: 1234,
            ..WorldMeta::default()
        },
    )
    .unwrap();
    (store, dir)
}

#[test]
fn environment_save_roundtrips_across_reopen() {
    let reg = WeatherRegistry::new();
    let mut env = Environment::new(DEFAULT_DAY_MS).unwrap();
    env.advance_to(180_000, 77, &reg);
    env.set_time_of_day(TimeOfDay::Night.phase_ms(DEFAULT_DAY_MS));
    env.set_weather(WEATHER_THUNDER, &reg).unwrap();

    let (mut store, dir) = create_store("roundtrip");
    let saved = EnvironmentSave(env.clone());
    assert!(save_all(&mut store, &[&saved]).is_empty());
    assert!(dir.join(format!("state.{ENVIRONMENT_DOMAIN}.mws")).exists());
    drop(store);

    let mut reopened = DirStore::open(&dir, &Registry::new()).unwrap();
    let mut loaded = EnvironmentSave(Environment::new(DEFAULT_DAY_MS).unwrap());
    assert!(load_all(&mut reopened, &mut [&mut loaded]).is_empty());
    assert_eq!(loaded.0.sim_ms(), env.sim_ms());
    assert_eq!(loaded.0.solar_offset_ms(), env.solar_offset_ms());
    assert_eq!(loaded.0.phase_ms(), env.phase_ms());
    assert_eq!(loaded.0.weather(), WEATHER_THUNDER);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn corrupt_environment_state_is_rejected_and_preserves_existing() {
    let (mut store, dir) = create_store("corrupt");
    store
        .write_state(ENVIRONMENT_DOMAIN, b"MWEN-corrupt")
        .unwrap();

    let mut current = EnvironmentSave(Environment::new(DEFAULT_DAY_MS).unwrap());
    current.0.advance_to(5_000, 1, &WeatherRegistry::new());
    let before = current.clone();

    let problems = load_all(&mut store, &mut [&mut current]);
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains(ENVIRONMENT_DOMAIN));
    assert_eq!(current, before);
    assert_eq!(current.0.weather(), WEATHER_CLEAR);

    // 校验文件本身被篡改时，DirStore 会隔离损坏文件并上报。
    let valid = EnvironmentSave(Environment::new(DEFAULT_DAY_MS).unwrap());
    assert!(save_all(&mut store, &[&valid]).is_empty());
    let path = dir.join(format!("state.{ENVIRONMENT_DOMAIN}.mws"));
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[5] ^= 0xFF;
    std::fs::write(&path, bytes).unwrap();
    let problems = load_all(&mut store, &mut [&mut current]);
    assert_eq!(problems.len(), 1);
    assert!(!path.exists());
    assert!(path.with_extension("corrupt").exists());
    assert_eq!(current, before);
    let _ = std::fs::remove_dir_all(&dir);
}
