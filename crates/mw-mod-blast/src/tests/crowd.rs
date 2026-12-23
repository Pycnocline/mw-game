use super::cube;
use crate::crowd::{neighbours, strength};
use crate::wave::LEVELS;
use crate::Pos;

#[test]
fn counts_match_the_direct_definition() {
    let mut sites = cube(17, [-9, -3, 5]);
    sites.extend(cube(3, [40, 0, 0]));
    sites.extend((0..40).map(|i| [100 + i * 3, i % 5, -i * 2]));
    sites.sort_unstable();
    let fast = neighbours(&sites);
    for (p, n) in sites.iter().zip(fast) {
        let near = |q: &&Pos| (0..3).all(|a| (q[a] - p[a]).abs() <= 4);
        assert_eq!(n as usize, sites.iter().filter(near).count(), "{p:?}");
    }
}

#[test]
fn strength_grows_with_the_crowd_and_fits_the_levels() {
    assert_eq!(strength(1), 70);
    assert_eq!(strength(8), 112);
    assert_eq!(strength(729), 406);
    assert!((1..729).all(|n| strength(n) <= strength(n + 1)));
    assert!(usize::from(strength(729)) < LEVELS);
}
