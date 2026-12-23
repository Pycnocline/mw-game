//! 光照的两条单调性，固定种子随机输入。
use mw_wear::{hostile_may_spawn, light_at};

fn dice(mut seed: u64) -> impl FnMut(u64) -> u64 {
    move |n| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (seed >> 24) % n
    }
}

#[test]
fn light_never_grows_with_distance() {
    let mut next = dice(556);
    for _ in 0..2000 {
        let (source, near) = (next(256) as u8, next(40) as u32);
        let far = near + next(40) as u32;
        assert!(
            light_at(source, near) >= light_at(source, far),
            "{source} {near} {far}"
        );
    }
}

#[test]
fn brighter_never_turns_spawning_on() {
    let mut next = dice(557);
    for _ in 0..2000 {
        let (block, sky) = (next(16) as u8, next(16) as u8);
        let (more_block, more_sky) = (block + next(8) as u8, sky + next(8) as u8);
        if !hostile_may_spawn(block, sky) {
            assert!(
                !hostile_may_spawn(more_block, more_sky),
                "{block} {sky} {more_block} {more_sky}"
            );
        }
    }
}
