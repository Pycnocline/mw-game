//! 两次工厂推进之间原地换箱，末态方块不变。已连好的管道应服从新箱当前的权限。
use super::*;
use mw_mod_containers::{commit, Access, ContainersDomain, ContainersStage, Intent, Kind, Locks};
use mw_runtime::action::Domain;

const OWNER: u64 = 23;
const PIPE_FACE: u32 = 2; // 箱在 x=5，末节管在 x=4，从 -X 面接入。

fn update(server: &mut Containers, at: u64, access: Option<Access>, intent: Option<Intent>) {
    let mut stage = ContainersStage::default();
    if let Some(op) = intent {
        let checked = ContainersDomain::check(server, &op).unwrap();
        ContainersDomain::apply(server, &mut stage, &checked.plan).unwrap();
    }
    // 无归属旧箱的拆除只有清空差量，不会额外写一条归属记录。
    if access.is_some() || server.locks.get(pos_arr(CHEST)).is_some() {
        stage.set_access(pos_arr(CHEST), access);
    }
    commit(server, stage, at);
}

fn replace_and_lock(server: &mut Containers) -> Access {
    let pos = pos_arr(CHEST);
    update(server, 0, None, Some(Intent::Clear { pos, expect: None }));
    let mut access = Access::placed(OWNER);
    update(
        server,
        0,
        Some(access.clone()),
        Some(Intent::Create {
            pos,
            kind: Kind::Chest,
            slots: 27,
        }),
    );
    assert!(access.install(OWNER, true));
    update(server, 0, Some(access.clone()), None);
    access
}

fn exercise(owned: bool) {
    let mut server = server_chests();
    if owned {
        let mut saved = Locks::default();
        saved.set(pos_arr(CHEST), Some(Access::placed(7).into()));
        server.locks = Locks::decode(&saved.encode().unwrap()).unwrap();
    }
    let mut host = prepared(&mut server);
    assert_eq!(host.state.industry.pipes().run_count(), 1);
    let mut access = replace_and_lock(&mut server);

    // 拆除和原位放回各写一次地形，区块修订从 1 到 3；随后只更新授权，管线不改。
    let terrain = snapshot();
    let revisions = BTreeMap::from([([0, 0, 0], 3)]);
    let advance = |host: &mut FactoryHost, server: &mut Containers| {
        let now = host.clock_ms();
        for t in (now + STEP_MS..=now + 30_000).step_by(STEP_MS as usize) {
            host.step_chests(&terrain, &revisions, t, server).unwrap();
        }
    };

    // 每轮投入 2 矿，独立得到 3 粉。未授权时粉留在机器或管中，授权后应全部入箱。
    for round in 0u32..2 {
        let stage = insert_stage(&host, 2, None).unwrap();
        host.commit(&stage).unwrap();
        advance(&mut host, &mut server);
        let (in_chest, ore, in_machine) = totals(&mut host, &server);
        let transit = host.state.industry.pipes().in_transit();
        assert_eq!((in_chest, ore, in_machine + transit), (round * 3, 0, 3));
        assert!(transit > 0, "已接管道有货等候入箱");

        assert!(access.edit(OWNER, true, PIPE_FACE, true));
        update(&mut server, host.clock_ms(), Some(access.clone()), None);
        advance(&mut host, &mut server);
        assert_eq!(totals(&mut host, &server), ((round + 1) * 3, 0, 0));
        assert_eq!(host.state.industry.pipes().in_transit(), 0);

        if round == 0 {
            assert!(access.edit(OWNER, true, PIPE_FACE, false));
            update(&mut server, host.clock_ms(), Some(access.clone()), None);
        }
    }
}

#[test]
fn replaced_legacy_chest_checks_live_pipe_grants() {
    exercise(false);
}

#[test]
fn replaced_owned_chest_checks_live_pipe_grants() {
    exercise(true);
}
