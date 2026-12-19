//! 环境快照线协议往返、线标签预留与损坏拒绝测试。

use mw_wire::{
    decode_environment, encode_environment, open, open_environment, seal, seal_environment,
    EnvironmentSync, Kind, WireError, WIRE_VERSION,
};
use mw_world::environment::{
    Environment, TimeOfDay, WeatherRegistry, DEFAULT_DAY_MS, WEATHER_RAIN, WEATHER_THUNDER,
};

fn sample_env() -> Environment {
    let reg = WeatherRegistry::new();
    let mut env = Environment::new(DEFAULT_DAY_MS).unwrap();
    env.advance_to(125_000, 42, &reg);
    env.set_time_of_day(TimeOfDay::Midnight.phase_ms(DEFAULT_DAY_MS));
    env.set_weather(WEATHER_THUNDER, &reg).unwrap();
    env
}

#[test]
fn environment_wire_tag_is_eight_and_nine_stays_unassigned() {
    let sync = EnvironmentSync {
        revision: 7,
        env: sample_env(),
    };
    let frame = seal_environment(WIRE_VERSION, &sync).unwrap();
    assert_eq!(frame[4], 8, "Kind::Environment wire tag must be 8");
    let (ver, kind, payload) = open(&frame).unwrap();
    assert_eq!((ver, kind), (WIRE_VERSION, Kind::Environment));
    assert_eq!(decode_environment(payload).unwrap(), sync);

    let unassigned = 9u8;
    let mut forged = frame.clone();
    forged[4] = unassigned;
    let body_len = forged.len() - 4;
    let crc = mw_wire::crc32(&forged[..body_len]).to_le_bytes();
    forged[body_len..].copy_from_slice(&crc);
    assert_eq!(open(&forged), Err(WireError::BadKind(unassigned)));
}

#[test]
fn environment_roundtrip_preserves_clocks_offset_and_weather() {
    let reg = WeatherRegistry::new();
    let mut env = Environment::new(DEFAULT_DAY_MS).unwrap();
    env.advance_to(345_678, 99, &reg);
    env.set_time_of_day(TimeOfDay::Sunset.phase_ms(DEFAULT_DAY_MS));
    env.set_weather(WEATHER_RAIN, &reg).unwrap();

    let sync = EnvironmentSync {
        revision: 42,
        env: env.clone(),
    };
    let frame = seal_environment(WIRE_VERSION, &sync).unwrap();
    let (ver, decoded) = open_environment(&frame).unwrap();
    assert_eq!(ver, WIRE_VERSION);
    assert_eq!(decoded.revision, 42);
    assert_eq!(decoded.env.sim_ms(), env.sim_ms());
    assert_eq!(decoded.env.solar_offset_ms(), env.solar_offset_ms());
    assert_eq!(decoded.env.weather(), WEATHER_RAIN);
    assert_eq!(decoded.env.phase_ms(), env.phase_ms());
}

#[test]
fn environment_rejects_corrupt_trailing_truncated_and_wrong_kind() {
    let sync = EnvironmentSync {
        revision: 3,
        env: sample_env(),
    };
    let mut payload = encode_environment(&sync);
    payload.push(0xAA);
    assert_eq!(decode_environment(&payload), Err(WireError::BadRun));

    let short = encode_environment(&sync);
    assert_eq!(
        decode_environment(&short[..short.len() - 5]),
        Err(WireError::Truncated)
    );

    let mut bad_env = vec![];
    bad_env.push(1); // revision = 1
    bad_env.push(4); // env len = 4
    bad_env.extend_from_slice(b"NOPE");
    assert_eq!(decode_environment(&bad_env), Err(WireError::BadRun));

    let wrong = seal(WIRE_VERSION, Kind::Request, &encode_environment(&sync));
    assert_eq!(open_environment(&wrong), Err(WireError::BadKind(5)));
}
