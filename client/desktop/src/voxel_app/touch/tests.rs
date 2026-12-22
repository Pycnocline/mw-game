use super::*;

const SIZE: Vec2 = Vec2::new(900., 410.);
const RIGHT: Vec2 = Vec2::new(600., 200.);

fn after(start: Instant, ms: u64) -> Instant {
    start + Duration::from_millis(ms)
}

#[test]
fn a_short_still_touch_is_a_tap_and_does_not_turn_the_view() {
    let (mut t, now) = (Touch::default(), Instant::now());
    assert_eq!(t.down(1, RIGHT, SIZE, &[], now), None);
    t.moved(1, RIGHT + Vec2::splat(3.));
    assert_eq!(t.take(now).look, Vec2::ZERO);
    assert_eq!(t.up(1, after(now, 100)), Some(Act::Use));
}

#[test]
fn dragging_turns_and_never_uses_or_digs() {
    let (mut t, now) = (Touch::default(), Instant::now());
    t.down(1, RIGHT, SIZE, &[], now);
    t.moved(1, RIGHT + Vec2::new(40., 0.));
    let held = t.take(after(now, 1000));
    assert!(held.look.x > 0. && !held.dig);
    assert_eq!(t.take(after(now, 1000)).look, Vec2::ZERO, "只算一次");
    assert_eq!(t.up(1, after(now, 1010)), None);
}

#[test]
fn holding_still_digs_until_lifted_even_while_turning() {
    let (mut t, now) = (Touch::default(), Instant::now());
    t.down(1, RIGHT, SIZE, &[], now);
    assert!(!t.take(after(now, 100)).dig);
    assert!(t.take(after(now, 300)).dig);
    t.moved(1, RIGHT + Vec2::new(40., 0.));
    assert!(t.take(after(now, 400)).dig);
    assert_eq!(t.up(1, after(now, 500)), None, "挖完抬手不再算点击");
    assert!(!t.take(after(now, 500)).dig);
}

#[test]
fn walking_and_turning_work_together() {
    let (mut t, now) = (Touch::default(), Instant::now());
    let left = Vec2::new(120., 300.);
    t.down(1, left, SIZE, &[], now);
    t.down(2, RIGHT, SIZE, &[], now);
    t.moved(1, left - Vec2::new(0., 200.));
    t.moved(2, RIGHT + Vec2::new(-30., 0.));
    let held = t.take(now);
    assert_eq!(held.walk, Vec2::new(0., 1.));
    assert!(held.sprint && held.look.x < 0.);
    t.cancel(1);
    assert_eq!(t.take(now).walk, Vec2::ZERO);
}

#[test]
fn buttons_and_slots_win_over_looking() {
    let (mut t, now) = (Touch::default(), Instant::now());
    let jump = Button::Jump.at(SIZE);
    assert_eq!(
        t.down(1, jump, SIZE, &[], now),
        Some(Act::Press(Button::Jump))
    );
    assert!(t.take(now).jump);
    let sneak = Button::Sneak.at(SIZE);
    t.down(2, sneak, SIZE, &[], now);
    t.up(2, now);
    assert!(t.take(now).sneak, "抬手后还潜行");
    t.down(2, sneak, SIZE, &[], now);
    assert!(!t.take(now).sneak);
    let slots = [(Vec2::new(300., 370.), 40.), (Vec2::new(340., 370.), 40.)];
    let at = Vec2::new(345., 380.);
    assert_eq!(t.down(3, at, SIZE, &slots, now), Some(Act::Slot(1)));
    assert_eq!(t.up(3, now), None);
}

#[test]
fn buttons_do_not_overlap_on_a_small_phone() {
    let size = Vec2::new(640., 340.);
    for (i, a) in BUTTONS.iter().enumerate() {
        for b in &BUTTONS[i + 1..] {
            assert!(
                a.at(size).distance(b.at(size)) >= RADIUS * 2.,
                "{a:?} {b:?}"
            );
        }
    }
}

#[test]
fn clearing_stops_everything() {
    let (mut t, now) = (Touch::default(), Instant::now());
    t.down(1, Button::Jump.at(SIZE), SIZE, &[], now);
    t.down(2, Button::Sneak.at(SIZE), SIZE, &[], now);
    t.clear();
    assert_eq!(t.take(now), Held::default());
    assert!(t.seen());
}
