//! 暂存差量的编码往返与同组叠加。

mod common;

use common::*;
use mw_mod_containers::{
    commit, Containers, ContainersDomain, ContainersStage, Dir, Intent, Write,
};
use mw_runtime::action::{Domain, Reject, Stage};

fn transfer(slot: u32, count: u32, dir: Dir, key: mw_runtime::action::ResKey) -> Intent {
    Intent::Transfer {
        pos: POS,
        slot,
        count,
        dir,
        key,
        expect: None,
    }
}

#[test]
fn stage_codec_round_trips_and_rejects_garbage() {
    let c = world_with(27, &[(0, worn("pick", 7), 1)]);
    let take =
        ContainersDomain::check(&c, &transfer(0, 1, Dir::ToPlayer, worn("pick", 7))).unwrap();
    let mut stage = ContainersStage::default();
    ContainersDomain::apply(&c, &mut stage, &take.plan).unwrap();
    let bytes = stage.encode();
    assert_eq!(ContainersStage::decode(&bytes).unwrap(), stage);
    assert_eq!(stage.encode(), bytes);
    assert!(ContainersStage::default().is_empty() && !stage.is_empty());
    for end in 0..bytes.len() {
        assert!(ContainersStage::decode(&bytes[..end]).is_err());
    }
    let mut extra = bytes.clone();
    extra.push(0);
    assert!(ContainersStage::decode(&extra).is_err());
}

#[test]
fn apply_sees_earlier_staged_writes_in_the_same_group() {
    let c = world_with(27, &[(0, plain("stone"), 60)]);
    let step = |n| transfer(0, n, Dir::FromPlayer, plain("stone"));
    let first = ContainersDomain::check(&c, &step(2)).unwrap();
    let second = ContainersDomain::check(&c, &step(3)).unwrap();
    let mut stage = ContainersStage::default();
    ContainersDomain::apply(&c, &mut stage, &first.plan).unwrap();
    // 单看视图放 3 件放得下（60+3<=64），叠在已暂存的 62 上放不下。
    assert!(matches!(
        ContainersDomain::apply(&c, &mut stage, &second.plan),
        Err(Reject::NoSpace { short: 1, .. })
    ));
    let Some(Write::Image(img)) = stage.write(POS) else {
        panic!("缺写入")
    };
    assert_eq!(img[0], Some((plain("stone"), 62)));
}

#[test]
fn clear_conflicts_when_group_changed_contents_after_check() {
    let c = world_with(27, &[(0, plain("stone"), 5)]);
    let clear = ContainersDomain::check(
        &c,
        &Intent::Clear {
            pos: POS,
            expect: None,
        },
    )
    .unwrap();
    let add = ContainersDomain::check(&c, &transfer(1, 1, Dir::FromPlayer, plain("gear"))).unwrap();
    let mut stage = ContainersStage::default();
    ContainersDomain::apply(&c, &mut stage, &add.plan).unwrap();
    assert_eq!(
        ContainersDomain::apply(&c, &mut stage, &clear.plan),
        Err(Reject::Conflict)
    );
}

#[test]
fn a_moved_furnace_keeps_its_fire_and_swaps_lose_nothing() {
    let mut c = Containers::new(items());
    let (a, b, gone) = ([1, 2, 3], [9, 9, 9], [0, 0, 0]);
    let mut stage = ContainersStage::default();
    let stone = |n| Some((plain("stone"), n));
    stage.put(a, Write::Furnace(vec![stone(3), None, None, None]));
    stage.put(b, Write::Image(vec![stone(5)]));
    commit(&mut c, stage, 0);
    let revs = [c.revision(a), c.revision(b)];

    // 同一条里先改内容再搬，两处互换。
    let mut stage = ContainersStage::default();
    stage.put(b, Write::Image(vec![stone(4)]));
    stage.relocate([(a, b), (b, a), (gone, [7, 7, 7])]);
    assert_eq!(ContainersStage::decode(&stage.encode()), Ok(stage.clone()));
    commit(&mut c, stage, 0);
    assert_eq!(c.get(a).unwrap().keyed(), vec![stone(4)]);
    assert_eq!(c.get(b).unwrap().keyed()[0], stone(3));
    assert!(c.get(b).unwrap().burn().is_some() && c.get(a).unwrap().burn().is_none());
    assert!(c.get([7, 7, 7]).is_none());
    assert!(c.revision(a) > revs[0] && c.revision(b) > revs[1]);

    // 坐标整体换算只动写入的位置。
    let mut stage = ContainersStage::default();
    stage.put(a, Write::Remove);
    let there = stage.shifted(|p| p.map(|v| v + 1));
    assert_eq!(there.write([2, 3, 4]), Some(&Write::Remove));
}
