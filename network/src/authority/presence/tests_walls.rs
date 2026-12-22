//! 会转的大环旁边穿不了墙：主世界的墙挡住环上的人，环上的墙挡住主世界里的人。
use super::tests_aboard::rig;
use super::*;

#[test]
fn world_blocks_beside_the_ring_still_stop_a_rider() -> Result<()> {
    let wall: Vec<_> = (0..5)
        .flat_map(|y| (-3..4).flat_map(move |z| [[4, y, z], [-5, y, z]]))
        .collect();
    let mut rig = rig(&wall, &[])?;
    assert!(rig.ride([0.0; 3])?);
    for by in [6.0, -6.0] {
        rig.wait(20);
        assert!(!rig.ride([by, 0.0, 0.0])?, "{by}");
        rig.wait(20);
    }
    Ok(())
}

#[test]
fn getting_on_and_off_cannot_skip_walls_or_distance() -> Result<()> {
    let mut rig = rig(&[[3, 1, 0], [3, 2, 0]], &[])?;
    let ground = rig.feet();
    // 没有这个结构。
    let real = std::mem::replace(&mut rig.space, 77);
    assert!(!rig.ride([0.0; 3])?);
    rig.space = real;
    rig.wait(400);
    assert!(!rig.ride([60.0, 0.0, 0.0])?, "不能一步登上远处");
    assert!(rig.ride([0.0; 3])?);
    rig.wait(400);
    let here = rig.feet();
    assert!(!rig.leave([here[0] + 20.0, here[1], here[2]])?);
    // 眼前有墙：落点在墙的另一边，距离在限度以内也不行。
    assert!(here[0] < 2.6, "{here:?}");
    assert!(!rig.leave([4.6, ground[1], ground[2]])?);
    assert!(rig.leave([here[0], here[1] + 0.2, here[2]])?);
    // 刚下来就想靠来回换多走几格：九格超过了平时的限度，只有歇过的换乘能放宽到。
    rig.wait(400);
    assert!(!rig.ride_from_here(9.0)?);
    rig.wait(700);
    assert!(rig.ride_from_here(9.0)?);
    Ok(())
}

#[test]
fn ring_walls_stop_players_who_are_not_aboard() -> Result<()> {
    let mut rig = rig(&[], &[[2, 0, 0], [2, 1, 0], [-2, 0, 0], [-2, 1, 0]])?;
    let ground = rig.feet();
    // 不报自己上了环，用主世界坐标走，环上的墙照样在。
    for by in [3.5, -3.5] {
        rig.wait(320);
        let to = [ground[0] + by, ground[1] + 0.4, ground[2]];
        assert!(!rig.leave(to)?, "{by}");
    }
    assert!(rig.leave([ground[0], ground[1] + 0.3, ground[2]])?);
    Ok(())
}

#[test]
fn nobody_boards_or_walks_through_solid_rock() -> Result<()> {
    // 出生点一侧是一大块岩石。环的坐标可以伸进岩石里，人不能。
    let rock: Vec<_> = (3..12)
        .flat_map(|x| (-1..8).flat_map(move |y| (-4..5).map(move |z| [x, y, z])))
        .collect();
    let mut rig = rig(&rock, &[])?;
    let ground = rig.feet();
    for to in [2.4, 2.9, 3.4, 4.5] {
        rig.wait(400);
        let deck = rig.st.decks.at(rig.space, rig.st.world.now_ms()).unwrap();
        let point = [ground[0] - 0.5 + to, ground[1], ground[2]].map(f64::from);
        let inside = deck.placed.point_in(point);
        let by = std::array::from_fn(|i| inside[i] as f32 - rig.start[i]);
        assert_eq!(rig.ride(by)?, to < 3.0, "{to}");
    }
    Ok(())
}

#[test]
fn being_carried_into_rock_does_not_open_a_tunnel() -> Result<()> {
    // 两边都是岩石，环转起来会把站着不动的人带进去。
    let rock: Vec<_> = (3..12)
        .flat_map(|x| (-3..8).flat_map(move |y| (-4..5).map(move |z| (x, y, z))))
        .flat_map(|(x, y, z)| [[x, y, z], [-x, y, z]])
        .collect();
    let mut rig = rig(&rock, &[])?;
    let ground = rig.feet();
    assert!(rig.ride([0.0; 3])?);
    for _ in 0..12 {
        rig.wait(100);
        assert!(rig.ride([0.0; 3])?, "站着不动总是可以的");
    }
    let depth = |feet: [f32; 3]| (feet[0] - 0.5).abs() - 2.5;
    assert!(depth(rig.feet()) > 1.0, "{:?}", rig.feet());
    let onward = |rig: &super::tests_aboard::Rig, by: f32| {
        let deck = rig.st.decks.at(rig.space, rig.st.world.now_ms()).unwrap();
        let way = (rig.feet()[0] - ground[0]).signum() * by;
        let mut to = rig.feet().map(f64::from);
        to[0] += f64::from(way);
        let to = deck.placed.point_in(to);
        std::array::from_fn(|i| to[i] as f32 - rig.start[i])
    };
    let deeper = onward(&rig, 1.5);
    assert!(!rig.ride(deeper)?, "不能接着往里走");
    Ok(())
}
