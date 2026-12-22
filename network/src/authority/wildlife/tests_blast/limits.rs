//! 谁能炸、炸得到哪、几个人同时炸，以及崩在半路。

use super::*;
use crate::authority::terrain::bulk::group;
use crate::authority::{CommandPerm, ServerCommand};
use mw_session::OpId;

const HOME: ChunkPos = ChunkPos::new(0, 0, 0);
const NEXT: ChunkPos = ChunkPos::new(1, 0, 0);

/// 每名玩家只有列出的那些区块。
fn fence(st: &mut AuthorityState, lands: &[(u8, &[ChunkPos])]) {
    let mut grants = AuthorityGrants::new();
    for &(n, land) in lands {
        for &at in land {
            let id = PlayerId(n.into());
            grants.grant(hash_ticket(&[n; 32]), id, 1, at).unwrap();
        }
    }
    st.grants = grants;
}

/// 拉杆送出信号点着旁边的炸药，只在人人可用时；信号炸不进有玩家不能改的地界。
#[test]
fn a_signal_lights_charges_only_where_everyone_may_build() {
    let bomb = [15, 8, 8];
    let pull = |st: &mut AuthorityState| {
        run(st, 2);
        st.land_bulk(&group(&[([14, 8, 8], LEVER_ON)])).unwrap();
        run(st, 20);
    };
    for access in [BlastAccess::Off, BlastAccess::Admins] {
        let mut st = host(2, &[(bomb, CHARGE)]);
        st.grants.set_blast_access(access);
        pull(&mut st);
        assert_eq!(at(&st, bomb), CHARGE, "{access:?}");
    }
    let mut open = host(2, &[(bomb, CHARGE)]);
    open.grants.set_blast_access(BlastAccess::Everyone);
    pull(&mut open);
    assert!(holes(&open, NEXT) > 0);
    let mut fenced = host(2, &[(bomb, CHARGE)]);
    fence(&mut fenced, &[(1, &[HOME, NEXT]), (2, &[HOME])]);
    fenced.grants.set_blast_access(BlastAccess::Everyone);
    pull(&mut fenced);
    assert!(holes(&fenced, HOME) > 0);
    assert_eq!(holes(&fenced, NEXT), 0);
    // 一个登记玩家都没有：谁的地界都不是，不炸。
    let mut nobody = host(2, &[(bomb, CHARGE)]);
    nobody.grants = AuthorityGrants::new();
    nobody.grants.set_blast_access(BlastAccess::Everyone);
    pull(&mut nobody);
    assert_eq!(at(&nobody, bomb), CHARGE);
}

/// 被封禁的人进不来，不拖累别人的信号。
#[test]
fn a_banned_player_does_not_block_signals() {
    let mut st = host(1, &[(BOMB, CHARGE)]);
    st.grants.set_blast_access(BlastAccess::Everyone);
    st.grants.ban(Q);
    assert_eq!(st.ignite_by_signal(&[BOMB], 50).unwrap(), 1);
    run(&mut st, 10);
    assert_eq!(at(&st, BOMB), AIR);
}

/// 两个人在各自的地里点，互不熄火；第三个人不能让别人的炸药失效。
#[test]
fn two_lighters_on_their_own_land_both_get_their_blast() {
    let far = ChunkPos::new(0, 1, 1);
    let (mine, yours) = (BOMB, [8, 24, 24]);
    let mut st = host(2, &[(mine, CHARGE), (yours, CHARGE)]);
    fence(&mut st, &[(1, &[HOME]), (2, &[far])]);
    st.grants.set_blast_access(BlastAccess::Everyone);
    st.ignite_charges(P, &[mine], 400).unwrap();
    run(&mut st, 2);
    assert_eq!(st.ignite_charges(Q, &[mine], 50).unwrap(), 0, "已经点着");
    st.ignite_charges(Q, &[yours], 400).unwrap();
    run(&mut st, 20);
    assert!(holes(&st, HOME) > 20 && holes(&st, far) > 20);
    assert_eq!(holes(&st, NEXT), 0);
    assert!(st.blast_idle());
}

/// 许多人同时起爆：轮流推进，谁也不落下。
#[test]
fn many_lighters_take_turns_and_all_go_off() {
    let sites: Vec<_> = (0..8)
        .map(|i| [8 + i % 2 * 16, 8 + i / 2 % 2 * 16, 8 + i / 4 * 16])
        .collect();
    let put: Vec<_> = sites.iter().map(|&p| (p, CHARGE)).collect();
    let mut st = host(2, &put);
    let all: Vec<_> = terrain(&st).chunks.keys().copied().collect();
    let lands: Vec<_> = (1..=8).map(|n| (n, &all[..])).collect();
    fence(&mut st, &lands);
    st.grants.set_blast_access(BlastAccess::Everyone);
    for (i, &p) in sites.iter().enumerate() {
        let who = PlayerId(i as u64 + 1);
        assert_eq!(st.ignite_charges(who, &[p], 50).unwrap(), 1);
    }
    run(&mut st, 80);
    assert!(st.blast_idle());
    assert!(sites.iter().all(|&p| at(&st, p) == AIR));
}

/// 从人人可用改成只许管理员：别人正在烧的引信熄灭，管理员的照烧。
#[test]
fn tightening_the_switch_puts_out_the_fuses_of_those_it_excludes() {
    let other = [2, 2, 2];
    let mut st = host(1, &[(BOMB, CHARGE), (other, CHARGE)]);
    st.grants.set_blast_access(BlastAccess::Everyone);
    st.ignite_charges(Q, &[BOMB], 200).unwrap();
    st.grants.set_blast_access(BlastAccess::Admins);
    run(&mut st, 10);
    assert_eq!(at(&st, BOMB), CHARGE);
    st.ignite_charges(P, &[other], 50).unwrap();
    run(&mut st, 10);
    assert_eq!(at(&st, other), AIR);
}

/// 有写方块命令的人也要过同一道开关。
#[test]
fn the_setblock_command_obeys_the_switch() {
    let mut st = host(1, &[]);
    st.grants.grant_command(Q, CommandPerm::SetBlock);
    st.grants.grant_command(P, CommandPerm::SetBlock);
    let mut op = 0;
    let mut put = |st: &mut AuthorityState, ticket: u8, name: &str| {
        op += 1;
        let line = format!("/setblock 8 8 8 {name}");
        let cmd = ServerCommand::parse(&line).unwrap();
        crate::authority::exec_srv::execute_server_command(st, &[ticket; 32], OpId(op), &line, &cmd)
    };
    for name in ["charge", "base:charge", "charge_lit"] {
        assert!(put(&mut st, 2, name).is_err(), "{name}");
    }
    assert!(put(&mut st, 1, "charge_lit").is_err());
    assert_eq!(at(&st, BOMB), STONE);
    put(&mut st, 1, "charge").unwrap();
    assert_eq!(at(&st, BOMB), CHARGE);
}

/// 存档点落在炸到一半，之后崩溃：日志补上的地形比爆炸状态新，恢复后不会多炸一遍。
#[test]
fn a_crash_in_the_middle_of_a_blast_never_digs_or_drops_more() {
    let sites: Vec<_> = (0..1000)
        .map(|i| [27 + i % 10, 27 + i / 10 % 10, 27 + i / 100])
        .collect();
    let put: Vec<_> = sites.iter().map(|&p| (p, CHARGE)).collect();
    let dug = |st: &AuthorityState| -> usize {
        let chunks = terrain(st).chunks.keys();
        chunks.map(|&c| holes(st, c)).sum()
    };
    let finish = |st: &mut AuthorityState| {
        for _ in 0..400 {
            run(st, 1);
            if st.blast_idle() {
                return (dug(st), dropped(st));
            }
        }
        panic!("炸不完");
    };
    let mut whole = host(4, &put);
    whole.ignite_charges(P, &sites, 50).unwrap();
    let whole = finish(&mut whole);
    for more in [4, 8] {
        let dir = tempfile::tempdir().unwrap();
        let mut st = host(4, &put);
        st.handoff = Some(HandoffLog::open(dir.path()).unwrap());
        st.ignite_charges(P, &sites, 50).unwrap();
        run(&mut st, 3);
        let mut store = MemoryStore::default();
        st.wildlife.save(&mut store).unwrap();
        run(&mut st, more);
        let before = dug(&st);
        drop(st.handoff.take());
        let mut back = host(4, &put);
        back.wildlife =
            Wildlife::open(&mut store, 0, 150, &BTreeSet::new(), Default::default()).unwrap();
        back.handoff = Some(HandoffLog::open(dir.path()).unwrap());
        recover(&mut back, 0).unwrap();
        assert_eq!(dug(&back), before);
        let after = finish(&mut back);
        assert!(
            after.0 <= whole.0 && after.1 <= whole.1,
            "{after:?} {whole:?}"
        );
    }
}

/// 死亡处的区块没加载，这一下伤害办不成：模拟照走。
#[test]
fn a_death_that_cannot_be_settled_does_not_stop_the_world() {
    let bomb = [2, 0, 8];
    let mut st = host(1, &[(bomb, CHARGE)]);
    st.admit_player(P, None, [0.5, 0.5, 8.5], 0);
    let cfg = st.vitals.state.config().clone();
    let mut rec = mw_mod_vitals::VitalsRec::fresh(&cfg);
    rec.snap.health = 1;
    st.vitals.state.insert(P.0, rec, 0);
    st.stand_for_test(P, [0.5, 0.5, 8.5]);
    st.ignite_charges(P, &[bomb], 50).unwrap();
    run(&mut st, 10);
    assert!(st.blast_idle());
    assert_eq!(at(&st, bomb), AIR);
}
