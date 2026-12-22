use mw_world::environment::{
    natural_span, Environment, TimeOfDay, WeatherRegistry, WeatherSpec, DEFAULT_DAY_MS,
    RAIN_SPELL_MS, THUNDER_SPELL_MS, WEATHER_CLEAR, WEATHER_GAP_MS, WEATHER_HOLD_MS, WEATHER_RAIN,
    WEATHER_THUNDER,
};

#[test]
fn set_time_of_day_preserves_sim_ms() {
    let reg = WeatherRegistry::new();
    let mut env = Environment::new(DEFAULT_DAY_MS).expect("valid day length");
    env.advance_to(305_000, 42, &reg);

    let before_sim = env.sim_ms();
    let day = TimeOfDay::Day.phase_ms(DEFAULT_DAY_MS);
    env.set_time_of_day(day);

    assert_eq!(env.sim_ms(), before_sim);
    assert_eq!(env.phase_ms(), day);
    assert!(!env.is_night());

    let night = TimeOfDay::Night.phase_ms(DEFAULT_DAY_MS);
    env.set_time_of_day(night);
    assert_eq!(env.sim_ms(), before_sim);
    assert_eq!(env.phase_ms(), night);
    assert!(env.is_night());

    let next_noon = TimeOfDay::Noon.phase_ms(DEFAULT_DAY_MS);
    env.set_time_of_day(next_noon);
    assert_eq!(env.sim_ms(), before_sim);
    assert_eq!(env.phase_ms(), next_noon);
    assert_eq!(env.day_index(), 1);
}

#[test]
fn sleep_rules_for_night_thunder_and_clear_day() {
    let reg = WeatherRegistry::new();
    let mut env = Environment::new(DEFAULT_DAY_MS).expect("valid day length");
    env.advance_to(10_000, 7, &reg);

    // 晴朗白天拒绝入睡。
    env.set_time_of_day(TimeOfDay::Noon.phase_ms(DEFAULT_DAY_MS));
    env.set_weather(WEATHER_CLEAR, &reg).expect("clear");
    assert!(env.try_sleep_to_dawn(&reg).is_err());
    assert_eq!(env.sim_ms(), 10_000);

    // 雷暴白天允许入睡并推进至下一次日出，sim_ms 保持不变。
    env.set_weather(WEATHER_THUNDER, &reg).expect("thunder");
    let skipped = env.try_sleep_to_dawn(&reg).expect("sleep in thunder");
    assert_eq!(skipped, 900_000);
    assert_eq!(env.phase_ms(), TimeOfDay::Sunrise.phase_ms(DEFAULT_DAY_MS));
    assert_eq!(env.sim_ms(), 10_000);

    // 夜晚晴朗允许入睡。
    env.set_weather(WEATHER_CLEAR, &reg).expect("clear");
    env.set_time_of_day(TimeOfDay::Night.phase_ms(DEFAULT_DAY_MS));
    let skipped_night = env.try_sleep_to_dawn(&reg).expect("sleep at night");
    assert_eq!(skipped_night, 450_000);
    assert_eq!(env.phase_ms(), TimeOfDay::Sunrise.phase_ms(DEFAULT_DAY_MS));
    assert_eq!(env.sim_ms(), 10_000);

    // 降雨白天仍不允许入睡。
    env.set_weather(WEATHER_RAIN, &reg).expect("rain");
    env.set_time_of_day(TimeOfDay::Day.phase_ms(DEFAULT_DAY_MS));
    assert!(env.try_sleep_to_dawn(&reg).is_err());
}

#[test]
fn advance_to_matches_single_and_segmented_steps() {
    let reg = WeatherRegistry::new();
    let seed = 0xDEAD_BEEF_1234_5678;
    let target = 40_000_000;

    let mut single = Environment::new(DEFAULT_DAY_MS).expect("valid");
    single.advance_to(target, seed, &reg);

    let mut segmented = Environment::new(DEFAULT_DAY_MS).expect("valid");
    for step in [1_000, 35_000, 60_000, 125_000, 480_000, 999_999, target] {
        segmented.advance_to(step, seed, &reg);
    }

    assert_eq!(single, segmented);
    assert_eq!(single.view(&reg), segmented.view(&reg));

    // 回退调用不会改变已推进状态。
    segmented.advance_to(100, seed, &reg);
    assert_eq!(segmented.sim_ms(), target);
}

#[test]
fn custom_weather_registration_and_validation() {
    let mut reg = WeatherRegistry::new();
    assert_eq!(reg.len(), 3);
    assert!(!reg.is_empty());

    let acid = WeatherSpec {
        id: "pack_a:acid_rain".into(),
        sky_light_penalty: 5,
        precipitation: 90,
        wetness: 95,
        thunder: false,
        allow_sleep: true,
    };
    reg.register(acid.clone()).expect("register custom weather");
    assert_eq!(reg.len(), 4);
    assert_eq!(reg.get("pack_a:acid_rain"), Some(&acid));

    // 重复标识应失败。
    assert!(reg.register(acid).is_err());
    // 非法标识与越界参数应失败。
    for bad_id in [
        "clear",
        "base:",
        ":rain",
        "Base:rain",
        "a:b:c",
        "pack:bad-name",
    ] {
        let spec = WeatherSpec {
            id: bad_id.into(),
            sky_light_penalty: 0,
            precipitation: 0,
            wetness: 0,
            thunder: false,
            allow_sleep: false,
        };
        assert!(reg.register(spec).is_err(), "should reject {bad_id}");
    }
    let bad_light = WeatherSpec {
        id: "pack_a:dark".into(),
        sky_light_penalty: 16,
        precipitation: 0,
        wetness: 0,
        thunder: false,
        allow_sleep: false,
    };
    assert!(reg.register(bad_light).is_err());
    let bad_rain = WeatherSpec {
        id: "pack_a:flood".into(),
        sky_light_penalty: 1,
        precipitation: 101,
        wetness: 0,
        thunder: false,
        allow_sleep: false,
    };
    assert!(reg.register(bad_rain).is_err());
    let bad_wet = WeatherSpec {
        id: "pack_a:soak".into(),
        sky_light_penalty: 1,
        precipitation: 0,
        wetness: 101,
        thunder: false,
        allow_sleep: false,
    };
    assert!(reg.register(bad_wet).is_err());
}

#[test]
fn binary_roundtrip_and_malformed_bytes() {
    let reg = WeatherRegistry::new();
    let mut env = Environment::new(DEFAULT_DAY_MS).expect("valid");
    env.advance_to(185_000, 99, &reg);
    env.set_time_of_day(TimeOfDay::Sunset.phase_ms(DEFAULT_DAY_MS));
    env.set_weather(WEATHER_THUNDER, &reg).expect("thunder");

    let bytes = env.to_bytes();
    let decoded = Environment::from_bytes(&bytes).expect("decode");
    assert_eq!(decoded, env);
    assert_eq!(decoded.view(&reg), env.view(&reg));

    // 截断、错魔数、错版本、尾部多余字节、零昼夜长度均应拒绝。
    assert!(Environment::from_bytes(&bytes[..10]).is_err());
    let mut bad_magic = bytes.clone();
    bad_magic[0] = b'X';
    assert!(Environment::from_bytes(&bad_magic).is_err());
    let mut bad_ver = bytes.clone();
    bad_ver[4..8].copy_from_slice(&3u32.to_le_bytes());
    assert!(Environment::from_bytes(&bad_ver).is_err());
    let mut trailing = bytes.clone();
    trailing.push(0);
    assert!(Environment::from_bytes(&trailing).is_err());
    let mut zero_day = bytes.clone();
    zero_day[8..16].copy_from_slice(&0u64.to_le_bytes());
    assert!(Environment::from_bytes(&zero_day).is_err());
    assert!(Environment::new(0).is_err());
}

#[test]
fn natural_weather_is_mostly_clear_with_long_spells() {
    const STEP: u64 = 10_000;
    const TOTAL: u64 = 40_000_000_000;
    let (mut wet, mut thunder) = (0u64, 0u64);
    let mut at = 0;
    while at < TOTAL {
        let span = natural_span(42, at);
        assert!(span.from_ms <= at && at < span.until_ms);
        let len = span.until_ms.min(TOTAL) - at;
        if span.id != WEATHER_CLEAR {
            wet += len;
        }
        if span.id == WEATHER_THUNDER {
            thunder += len;
        }
        at = span.until_ms.max(at + STEP);
    }
    // 平均间隔 80 分钟、一场雨 15 分钟，雨约占 15/95；雷暴再乘 8/88。
    let percent = |v: u64| v as f64 * 100.0 / TOTAL as f64;
    assert!((13.0..19.0).contains(&percent(wet)), "{}", percent(wet));
    assert!(
        (0.8..2.2).contains(&percent(thunder)),
        "{}",
        percent(thunder)
    );
    // 开局至少一个最短间隔内无雨，第一场雨长度在范围内。
    let first = natural_span(42, 0);
    assert_eq!((first.id, first.from_ms), (WEATHER_CLEAR, 0));
    assert!((WEATHER_GAP_MS.0..=WEATHER_GAP_MS.1).contains(&first.until_ms));
    let mut end = first.until_ms;
    while natural_span(42, end).id != WEATHER_CLEAR {
        end = natural_span(42, end).until_ms;
    }
    assert!((RAIN_SPELL_MS.0..=RAIN_SPELL_MS.1).contains(&(end - first.until_ms)));
    const { assert!(THUNDER_SPELL_MS.1 < RAIN_SPELL_MS.1) };
}

#[test]
fn manual_weather_holds_then_returns_and_sleeping_stops_rain() {
    let reg = WeatherRegistry::new();
    let mut env = Environment::new(DEFAULT_DAY_MS).expect("valid");
    env.set_weather(WEATHER_RAIN, &reg).expect("rain");
    env.advance_to(WEATHER_HOLD_MS - 1, 42, &reg);
    assert_eq!(env.weather(), WEATHER_RAIN);
    assert_eq!(Environment::from_bytes(&env.to_bytes()), Ok(env.clone()));
    env.advance_to(WEATHER_HOLD_MS, 42, &reg);
    assert_eq!(env.weather(), natural_span(42, WEATHER_HOLD_MS).id);

    // 自然降雨中睡觉：放晴，这场雨剩下的部分不再回来。
    let rain_start = natural_span(42, 0).until_ms;
    env.advance_to(rain_start, 42, &reg);
    assert_ne!(env.weather(), WEATHER_CLEAR);
    env.set_time_of_day(TimeOfDay::Night.phase_ms(DEFAULT_DAY_MS));
    env.try_sleep_to_dawn(&reg).expect("night");
    assert_eq!(env.weather(), WEATHER_CLEAR);
    env.advance_to(rain_start + RAIN_SPELL_MS.0 - 1, 42, &reg);
    assert_eq!(env.weather(), WEATHER_CLEAR);
}

#[test]
fn version_one_bytes_still_load() {
    let env = Environment::new(DEFAULT_DAY_MS).expect("valid");
    let mut old = env.to_bytes();
    old[4..8].copy_from_slice(&1u32.to_le_bytes());
    old.drain(32..40);
    assert_eq!(Environment::from_bytes(&old), Ok(env));
}
