use super::*;
use crate::{decode_v1, encode_v1};

/// 推进的切法不影响结果。
#[test]
fn step_size_does_not_change_the_outcome() {
    let play = |ms: u64| {
        let mut land = Land::new(48);
        let mut sites = cube(8, [-4, -6, -4]);
        sites.extend((0..6).map(|i| [10 + i * 4, 0, 0]));
        land.charge(&sites);
        let mut s = fire(&land, &sites[..1]);
        let mut log = Vec::new();
        let mut now = 0;
        while now < 20_000 {
            now += ms;
            let steps = s.advance(&land, now);
            steps.iter().for_each(|blown| land.write(blown));
            log.extend(steps);
        }
        assert!(s.is_idle());
        assert!(sites.iter().all(|&p| land.cell(p) == Some(Cell::AIR)));
        (log, land.over, crate::encode_v1(&s))
    };
    let base = play(50);
    assert!(base == play(100), "每次 100 毫秒");
    assert!(base == play(200), "每次 200 毫秒");
    assert!(base == play(10), "每次 10 毫秒");
}

/// 起爆点到 `p` 这一格的炸药在第几毫秒起爆。
fn fires_at(speed: u16, p: crate::Pos) -> u64 {
    let mut land = Land::new(64);
    // 一串相隔两格的炸药，波一段段往下点。
    let line: Vec<_> = (0..=p[0]).step_by(2).map(|x| [x, 0, 0]).collect();
    land.charge(&line);
    let mut s = fire(&land, &[[0, 0, 0]]);
    s.set_speed(speed);
    for now in (STEP_MS..60_000).step_by(STEP_MS as usize) {
        if land.step(&mut s, now).fired.contains(&p) {
            return now;
        }
    }
    panic!("一直没炸到 {p:?}");
}

#[test]
fn a_chain_travels_outwards_at_the_set_speed() {
    // 40 格、每秒 4 格约 10 秒，抖动不到半秒。
    let slow = fires_at(4, [40, 0, 0]);
    assert!((10_000..10_600).contains(&slow), "{slow}");
    let fast = fires_at(20, [40, 0, 0]);
    assert!((2_000..2_600).contains(&fast), "{fast}");
    // 近的先炸。
    assert!(fires_at(4, [8, 0, 0]) < fires_at(4, [20, 0, 0]));
}

#[test]
fn a_chain_saved_halfway_keeps_its_pace() {
    let mut land = Land::new(48);
    let line: Vec<_> = (0..=30).step_by(2).map(|x| [x, 0, 0]).collect();
    land.charge(&line);
    let mut s = fire(&land, &[[0, 0, 0]]);
    s.set_speed(10);
    for now in (STEP_MS..=1_000).step_by(STEP_MS as usize) {
        land.step(&mut s, now);
    }
    let back = decode_v1(&encode_v1(&s)).unwrap();
    assert_eq!(back.speed(), 10);
    assert_eq!(back.origins, s.origins);
}

#[test]
fn lighting_twice_keeps_the_earlier_fuse_and_removed_charges_do_nothing() {
    let mut land = Land::new(16);
    let p = [0, 0, 0];
    land.charge(&[p]);
    let mut s = BlastState::at(0);
    assert_eq!(s.ignite(&land, &[p, p, [1, 0, 0], [99, 0, 0]], 4000), 1);
    assert_eq!(s.ignite(&land, &[p], 9000), 0);
    assert_eq!(s.lit().collect::<Vec<_>>(), [(p, 4000)]);
    s.ignite(&land, &[p], 1000);
    assert_eq!(s.lit().collect::<Vec<_>>(), [(p, 1000)]);
    land.over.clear();
    for now in (0..=2000).step_by(50) {
        assert!(s.advance(&land, now).is_empty());
    }
    assert!(s.is_idle());
}

#[test]
fn parked_time_does_not_burn_the_fuse() {
    let mut land = Land::new(16);
    land.charge(&[[0; 3]]);
    let mut s = BlastState::at(0);
    s.ignite(&land, &[[0; 3]], 1000);
    s.advance(&land, 200);
    s.skip_to(100_200);
    for now in (100_250..101_000).step_by(50) {
        assert!(land.step(&mut s, now).fired.is_empty());
    }
    assert_eq!(land.step(&mut s, 101_000).fired, [[0; 3]]);
}

#[test]
fn long_idle_time_leaves_no_debt_and_a_loaded_fuse_burns_at_normal_speed() {
    let mut land = Land::new(16);
    let mut s = BlastState::at(0);
    // 没有炸药时一次走很久，之后点燃的引信仍按足额时长烧。
    s.advance(&land, 3_600_000);
    assert_eq!(s, BlastState::at(3_600_000));

    // 烧着引信时一次走太久会欠步。载入后放弃欠步，剩余的步数照常走完。
    land.charge(&[[0; 3]]);
    s.ignite(&land, &[[0; 3]], 60_000);
    s.advance(&land, 7_200_000);
    let burnt = s.steps - 3_600_000 / STEP_MS;
    let mut s = decode_v1(&encode_v1(&s)).unwrap();
    s.drop_backlog();
    let left = 60_000 - burnt * STEP_MS;
    assert_eq!(s.lit().collect::<Vec<_>>(), [([0; 3], left)]);
    assert!(land
        .step(&mut s, 7_200_000 + left - STEP_MS)
        .fired
        .is_empty());
}

#[test]
fn a_charge_is_announced_as_lit_before_it_fires() {
    let mut land = Land::new(64);
    let line: Vec<_> = (0..=20).step_by(2).map(|x| [x, 0, 0]).collect();
    land.charge(&line);
    let mut s = fire(&land, &[[0, 0, 0]]);
    let far = [20, 0, 0];
    let (mut armed, mut fired) = (None, None);
    for now in (STEP_MS..20_000).step_by(STEP_MS as usize) {
        let blown = land.step(&mut s, now);
        if blown.armed.contains(&far) {
            armed.get_or_insert(now);
        }
        if blown.fired.contains(&far) {
            fired = Some(now);
            break;
        }
    }
    let (armed, fired) = (armed.expect("没有预告"), fired.expect("没有起爆"));
    assert!(armed < fired, "{armed} {fired}");
    assert!(fired - armed <= 10 * STEP_MS, "{armed} {fired}");
}
