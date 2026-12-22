//! 睡觉：绑定重生点与床；只在宿主标明全员入睡时才跳夜；失败保持原状。
mod lifekit;

use lifekit::terrain::{BED, CAMPFIRE, STONE};
use lifekit::*;
use mw_actions::life::LifeAction;
use mw_mod_environment::{EnvironmentDomain, EnvironmentStage, Intent, Op};
use mw_runtime::action::{Domain, Reject};
use mw_world::environment::TimeOfDay;

fn sleep(all_asleep: bool) -> LifeAction {
    LifeAction::Sleep {
        bed: AHEAD,
        all_asleep,
    }
}

fn set_night(w: &mut World) {
    let intent = Intent {
        op: Op::SetTime {
            phase_ms: TimeOfDay::Sunset.phase_ms(DAY_MS) + 1000,
        },
        expect_rev: None,
    };
    let checked = EnvironmentDomain::check(&w.env, &intent).unwrap();
    let mut stage = EnvironmentStage::default();
    EnvironmentDomain::apply(&w.env, &mut stage, &checked.plan).unwrap();
    mw_mod_environment::commit(&mut w.env, &stage);
    assert!(w.env.env().is_night());
}

#[test]
fn binds_respawn_to_bed_and_leaves_time_alone_when_others_awake() {
    let mut w = World::new();
    w.put_block(AHEAD, BED);
    set_night(&mut w);
    let bytes = w.env.env().to_bytes();
    let rev = w.env.rev();
    let req = w.request(ME, sleep(false));
    let out = w.exec(&req).unwrap();
    let respawn = w.players.core(ME).unwrap().respawn.unwrap();
    assert_eq!(respawn.bed, Some(AHEAD));
    assert_eq!(respawn.pos, [0.5, 66.0, 2.5]);
    assert_eq!(out.output, vec![12, 0]);
    assert_eq!(w.env.env().to_bytes(), bytes, "没人说全员入睡就不跳夜");
    assert_eq!(w.env.rev(), rev);
    assert!(w.env.env().is_night());
}

#[test]
fn skips_night_only_when_flagged_and_never_moves_sim_clock() {
    let mut w = World::new();
    w.put_block(AHEAD, BED);
    set_night(&mut w);
    let sim = w.env.env().sim_ms();
    let req = w.request(ME, sleep(true));
    let out = w.exec(&req).unwrap();
    assert_eq!(out.output, vec![12, 1]);
    assert!(!w.env.env().is_night());
    assert_eq!(w.env.env().sim_ms(), sim);
    assert!(w.players.core(ME).unwrap().respawn.is_some());
}

#[test]
fn flagged_in_daytime_fails_whole_and_keeps_respawn_unbound() {
    let mut w = World::new();
    w.put_block(AHEAD, BED);
    let before = w.digest();
    let req = w.request(ME, sleep(true));
    assert!(matches!(w.exec(&req), Err(Reject::Invalid(_))));
    assert_eq!(w.digest(), before);
    assert_eq!(w.players.core(ME).unwrap().respawn, None);
}

#[test]
fn not_a_bed_or_dead_player_is_rejected_unchanged() {
    let mut w = World::new();
    w.put_block(AHEAD, STONE);
    let before = w.digest();
    let req = w.request(ME, sleep(false));
    assert!(matches!(w.exec(&req), Err(Reject::Invalid(_))));
    assert_eq!(w.digest(), before);

    let mut w = World::new();
    w.put_block(AHEAD, BED);
    w.kill(ME);
    let req = w.request(ME, sleep(false));
    assert!(matches!(w.exec(&req), Err(Reject::Invalid(_))));
    assert_eq!(w.players.core(ME).unwrap().respawn, None);
}

#[test]
fn a_campfire_skips_the_night_without_touching_the_respawn_point() {
    let mut w = World::new();
    w.put_block(AHEAD, CAMPFIRE);
    set_night(&mut w);
    let req = w.request(ME, sleep(true));
    let out = w.exec(&req).unwrap();
    assert_eq!(out.output, vec![12, 1]);
    assert!(!w.env.env().is_night());
    assert_eq!(w.players.core(ME).unwrap().respawn, None);
}
