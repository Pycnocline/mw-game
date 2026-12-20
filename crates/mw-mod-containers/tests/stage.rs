//! 暂存差量的编码往返与同组叠加。

mod common;

use common::*;
use mw_mod_containers::{ContainersDomain, ContainersStage, Dir, Intent, Write};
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
