use super::*;
use crate::{decode_v1, encode_v1, CHAIN_FUSE_MS};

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

#[test]
fn a_blast_lights_its_neighbours_after_a_short_fuse() {
    let mut land = Land::new(32);
    let (a, b, far) = ([0, 0, 0], [4, 0, 0], [30, 0, 0]);
    land.charge(&[a, b, far]);
    let mut s = fire(&land, &[a]);
    assert_eq!(land.step(&mut s, STEP_MS).fired, [a]);
    assert_eq!(s.lit().collect::<Vec<_>>(), [(b, CHAIN_FUSE_MS)]);
    assert!(s.advance(&land, STEP_MS + CHAIN_FUSE_MS - 1).is_empty());
    assert_eq!(land.step(&mut s, STEP_MS + CHAIN_FUSE_MS).fired, [b]);
    assert_eq!(land.cell(far), Some(Cell::CHARGE));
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
