//! 环境域测试：切段确定性、跳夜只动相位、设时、编码兼容、过期修订。

use crate::*;
use mw_runtime::action::Stage as _;
use mw_runtime::{Domain, Reject, Scope, System};
use mw_world::environment::{
    Environment, TimeOfDay, WeatherRegistry, WEATHER_HOLD_MS, WEATHER_RAIN,
};

const DAY: u64 = 1_200_000;
const SEED: u64 = 42;

fn fresh() -> EnvironmentState {
    let mut env = Environment::new(DAY).unwrap();
    env.set_time_of_day(TimeOfDay::Day.phase_ms(DAY));
    EnvironmentState::new(env, WeatherRegistry::new(), SEED)
}

fn run(s: &mut EnvironmentState, op: Op) -> Result<(), Reject> {
    let intent = Intent {
        op,
        expect_rev: None,
    };
    let checked = EnvironmentDomain::check(&*s, &intent)?;
    let mut stage = EnvironmentStage::default();
    EnvironmentDomain::apply(&*s, &mut stage, &checked.plan)?;
    // 编码往返后再提交，与系统命令路径一致。
    let stage = EnvironmentStage::decode(&stage.encode()).unwrap();
    commit(s, &stage);
    Ok(())
}

fn advance(s: &mut EnvironmentState, ms: u64) {
    run(s, Op::Advance { until_ms: ms }).unwrap();
}

#[test]
fn split_advances_match_one_big_advance() {
    let total = 40 * 60_000 + 12_345;
    let mut big = fresh();
    advance(&mut big, total);
    for step in [1_000u64, 59_999, 60_000, 77_777, 300_000] {
        let mut small = fresh();
        let mut t = 0;
        while t < total {
            t = (t + step).min(total);
            advance(&mut small, t);
        }
        assert_eq!(small.env.to_bytes(), big.env.to_bytes(), "步长 {step}");
    }
    assert_eq!(big.env.sim_ms(), total);
}

#[test]
fn frozen_advance_keeps_phase_but_moves_sim_and_weather() {
    let mut a = fresh();
    run(&mut a, Op::FreezeDaylight(true)).unwrap();
    let phase = a.env.phase_ms();
    let mut b = a.clone();
    advance(&mut a, 10 * 60_000);
    for t in 1..=10 {
        advance(&mut b, t * 60_000);
    }
    assert_eq!(a.env.phase_ms(), phase);
    assert_eq!(b.env.phase_ms(), phase);
    assert_eq!(a.env.sim_ms(), b.env.sim_ms());
    assert_eq!(a.env.weather(), b.env.weather());
    assert!(a.frozen());
}

#[test]
fn advance_rejects_going_back_and_noop_is_allowed() {
    let mut s = fresh();
    advance(&mut s, 5_000);
    assert!(matches!(
        run(&mut s, Op::Advance { until_ms: 4_999 }),
        Err(Reject::Invalid(_))
    ));
    run(&mut s, Op::Advance { until_ms: 5_000 }).unwrap();
}

#[test]
fn skip_night_only_changes_sun_phase() {
    let mut s = fresh();
    advance(&mut s, 50_000);
    run(
        &mut s,
        Op::SetTime {
            phase_ms: TimeOfDay::Night.phase_ms(DAY),
        },
    )
    .unwrap();
    let (sim, weather, frozen) = (s.env.sim_ms(), s.env.weather().to_owned(), s.frozen());
    let rev = s.rev();
    run(&mut s, Op::SkipNight).unwrap();
    assert_eq!(s.env.phase_ms(), TimeOfDay::Sunrise.phase_ms(DAY));
    assert_eq!(s.env.sim_ms(), sim);
    assert_eq!(s.env.weather(), weather);
    assert_eq!(s.frozen(), frozen);
    assert_eq!(s.rev(), rev + 1);
}

#[test]
fn skip_night_in_daylight_is_rejected_unchanged() {
    let mut s = fresh();
    let before = s.env.to_bytes();
    assert!(matches!(
        run(&mut s, Op::SkipNight),
        Err(Reject::Invalid(_))
    ));
    assert_eq!(s.env.to_bytes(), before);
    assert_eq!(s.rev(), 0);
}

#[test]
fn skip_night_allowed_by_thunder_in_daytime() {
    let mut s = fresh();
    run(&mut s, Op::SetWeather("base:thunder".into())).unwrap();
    run(&mut s, Op::SkipNight).unwrap();
    assert_eq!(s.env.phase_ms(), TimeOfDay::Sunrise.phase_ms(DAY));
}

#[test]
fn set_time_sets_phase_not_sim_clock() {
    let mut s = fresh();
    advance(&mut s, 123_456);
    run(&mut s, Op::SetTime { phase_ms: 777_000 }).unwrap();
    assert_eq!(s.env.phase_ms(), 777_000);
    assert_eq!(s.env.sim_ms(), 123_456);
    assert!(matches!(
        run(&mut s, Op::SetTime { phase_ms: DAY }),
        Err(Reject::Invalid(_))
    ));
}

#[test]
fn set_weather_validates_registry() {
    let mut s = fresh();
    run(&mut s, Op::SetWeather(WEATHER_RAIN.into())).unwrap();
    assert_eq!(s.env.weather(), WEATHER_RAIN);
    assert!(run(&mut s, Op::SetWeather("x:none".into())).is_err());
}

#[test]
fn stacked_applies_see_earlier_stage() {
    let s = fresh();
    let mut stage = EnvironmentStage::default();
    let night = Op::SetTime {
        phase_ms: TimeOfDay::Night.phase_ms(DAY),
    };
    for plan in [night, Op::SkipNight] {
        EnvironmentDomain::apply(&s, &mut stage, &plan).unwrap();
    }
    let mut t = s.clone();
    commit(&mut t, &stage);
    assert_eq!(t.env.phase_ms(), TimeOfDay::Sunrise.phase_ms(DAY));
}

#[test]
fn encoding_is_byte_compatible_with_single_player_save() {
    let mut s = fresh();
    advance(&mut s, 90_000);
    run(&mut s, Op::SetWeather(WEATHER_RAIN.into())).unwrap();
    let sys = EnvironmentSystem::new(s.clone());
    let mut expected = Vec::new();
    expected.extend_from_slice(b"MWEN");
    expected.extend_from_slice(&2u32.to_le_bytes());
    expected.extend_from_slice(&DAY.to_le_bytes());
    expected.extend_from_slice(&90_000u64.to_le_bytes());
    expected.extend_from_slice(&(TimeOfDay::Day.phase_ms(DAY)).to_le_bytes());
    expected.extend_from_slice(&(90_000 + WEATHER_HOLD_MS).to_le_bytes());
    expected.extend_from_slice(&(WEATHER_RAIN.len() as u32).to_le_bytes());
    expected.extend_from_slice(WEATHER_RAIN.as_bytes());
    assert_eq!(sys.save(), expected);
    let back = sys.restore(1, &expected).unwrap();
    assert_eq!(back.state().env.to_bytes(), expected);
    assert!(sys.restore(2, &expected).is_err());
    assert!(sys.restore(1, &expected[..20]).is_err());
}

#[test]
fn stale_pin_is_rejected_and_pins_are_whole_scope() {
    let mut s = fresh();
    let intent = |expect| Intent {
        op: Op::FreezeDaylight(true),
        expect_rev: expect,
    };
    let checked = EnvironmentDomain::check(&s, &intent(Some(0))).unwrap();
    assert_eq!(checked.reads, checked.writes);
    assert_eq!(checked.reads[0].scope, Scope::whole(ENVIRONMENT_ID));
    assert!(checked.ledger.0.is_empty());
    run(&mut s, Op::FreezeDaylight(true)).unwrap();
    let err = EnvironmentDomain::check(&s, &intent(Some(0))).unwrap_err();
    assert_eq!(
        err,
        Reject::Stale {
            scope: Scope::whole(ENVIRONMENT_ID),
            expected: 0,
            actual: 1
        }
    );
}

#[test]
fn stage_codec_roundtrip_and_rejects_garbage() {
    let st = EnvironmentStage {
        sim_ms: Some(9),
        solar_offset_ms: Some(-5),
        weather: Some("base:rain".into()),
        frozen: Some(true),
        weather_hold_until_ms: Some(77),
    };
    assert_eq!(EnvironmentStage::decode(&st.encode()).unwrap(), st);
    assert!(EnvironmentStage::default().is_empty());
    assert!(EnvironmentStage::decode(&[0x80]).is_err());
    assert!(EnvironmentStage::decode(&[0, 1]).is_err());
}

#[test]
fn system_command_commits_and_snapshots() {
    let mut sys = EnvironmentSystem::new(fresh());
    let st = EnvironmentStage {
        frozen: Some(true),
        ..Default::default()
    };
    let out = sys.command_as(0, 0, &st.encode()).unwrap();
    assert_eq!(out, 1u64.to_le_bytes());
    let snap = sys.snapshot();
    assert!(snap.frozen);
    assert_eq!(snap.rev, 1);
    assert!(sys.command_as(0, 0, &[0xff]).is_err());
}

#[test]
fn manifest_names_the_domain() {
    assert_eq!(MANIFEST.domains, &[ENVIRONMENT_ID]);
}
