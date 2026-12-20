//! `World::submit_group`：两系统同提交、过期修订、预检失败、幂等回放与置毒。

use mw_runtime::{
    BuildError, Builder, CommandError, Context, GroupCmd, MemoryStore, Module, ModuleSet, Part,
    RawCmd, RunError, System, Wake, World, WorldConfig,
};

const A: &str = "base:alpha";
const B: &str = "base:beta";

/// 负载首字节：0xFE 预检失败，0xFF 预检通过但提交失败，其余为增量。
struct Counter {
    name: &'static str,
    value: u64,
}

impl Module for Counter {
    fn id(&self) -> &'static str {
        self.name
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(Counter {
            name: self.name,
            value: 0,
        })
    }
}

impl System for Counter {
    type Snapshot = u64;
    fn name(&self) -> &'static str {
        self.name
    }
    fn tick(&mut self, _: &mut Context<'_>) -> Wake {
        Wake::Idle
    }
    fn preflight_command(&self, _: u64, _: u64, payload: &[u8]) -> Result<(), String> {
        match payload {
            [0xFE] => Err("预检拒绝".into()),
            _ => Ok(()),
        }
    }
    fn command(&mut self, _: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        match payload {
            [0xFF] => Err("提交失败".into()),
            [n] => {
                self.value += u64::from(*n);
                Ok(self.value.to_le_bytes().to_vec())
            }
            _ => Err("负载无效".into()),
        }
    }
    fn snapshot(&self) -> u64 {
        self.value
    }
    fn save(&self) -> Vec<u8> {
        self.value.to_le_bytes().to_vec()
    }
    fn restore(&self, _: u32, bytes: &[u8]) -> Result<Self, String> {
        Ok(Self {
            name: self.name,
            value: u64::from_le_bytes(bytes.try_into().map_err(|_| "存档无效")?),
        })
    }
}

fn world() -> World {
    let mut set = ModuleSet::new();
    set.add(Counter { name: A, value: 0 });
    set.add(Counter { name: B, value: 0 });
    set.build(WorldConfig::default()).unwrap()
}

fn part(target: &str, expected_revision: u64, payload: &[u8]) -> Part {
    Part {
        target: target.into(),
        expected_revision,
        payload: payload.to_vec(),
    }
}

fn group(op: u64, parts: Vec<Part>) -> GroupCmd {
    GroupCmd {
        player: 1,
        op,
        parts,
    }
}

fn state(w: &World) -> (u64, u64, u64, u64, u64) {
    let a = *w.snapshot_of::<u64>(A).unwrap().1;
    let b = *w.snapshot_of::<u64>(B).unwrap().1;
    (
        w.revision(A).unwrap(),
        w.revision(B).unwrap(),
        a,
        b,
        w.digest(),
    )
}

#[test]
fn success_bumps_both_revisions_and_republishes_snapshots() {
    let mut w = world();
    let receipts = w
        .submit_group(group(1, vec![part(A, 0, &[2]), part(B, 0, &[5])]))
        .unwrap();
    assert_eq!(receipts.len(), 2);
    assert_eq!(receipts[0].revision, 1);
    assert_eq!(receipts[1].revision, 1);
    assert_eq!(receipts[0].output, 2u64.to_le_bytes());
    assert_eq!(receipts[1].output, 5u64.to_le_bytes());
    assert_eq!(w.snapshot_of::<u64>(A), Some((1, &2)));
    assert_eq!(w.snapshot_of::<u64>(B), Some((1, &5)));
    // 读到自己的写入：下一条命令按新修订提交，旧修订过期。
    assert_eq!(
        w.submit(RawCmd {
            player: 1,
            op: 2,
            expected_revision: 0,
            target: A.into(),
            payload: vec![1],
        }),
        Err(CommandError::Stale {
            expected: 0,
            actual: 1
        })
    );
    let next = w
        .submit_group(group(3, vec![part(B, 1, &[1]), part(A, 1, &[1])]))
        .unwrap();
    assert_eq!(next[0].output, 6u64.to_le_bytes());
    assert_eq!(next[1].output, 3u64.to_le_bytes());
    assert_eq!(w.revision(A), Some(2));
}

#[test]
fn stale_revision_rejects_without_state_change() {
    let mut w = world();
    w.submit(RawCmd {
        player: 9,
        op: 1,
        expected_revision: 0,
        target: B.into(),
        payload: vec![1],
    })
    .unwrap();
    let before = state(&w);
    let err = w
        .submit_group(group(1, vec![part(A, 0, &[2]), part(B, 0, &[5])]))
        .unwrap_err();
    assert_eq!(
        err,
        CommandError::Stale {
            expected: 0,
            actual: 1
        }
    );
    assert_eq!(state(&w), before);
    assert!(w.poisoned().is_none());
    // 被拒绝的分组没有进账本，同号可用新修订重试。
    assert!(w
        .submit_group(group(1, vec![part(A, 0, &[2]), part(B, 1, &[5])]))
        .is_ok());
}

#[test]
fn unknown_target_empty_and_duplicate_parts_reject() {
    let mut w = world();
    let before = state(&w);
    assert_eq!(
        w.submit_group(group(1, vec![part(A, 0, &[1]), part("base:none", 0, &[1])])),
        Err(CommandError::UnknownTarget("base:none".into()))
    );
    assert!(matches!(
        w.submit_group(group(2, vec![])),
        Err(CommandError::Rejected(_))
    ));
    assert!(matches!(
        w.submit_group(group(3, vec![part(A, 0, &[1]), part(A, 0, &[1])])),
        Err(CommandError::Rejected(_))
    ));
    assert_eq!(state(&w), before);
}

#[test]
fn preflight_failure_rejects_without_state_change() {
    let mut w = world();
    let before = state(&w);
    let err = w
        .submit_group(group(1, vec![part(A, 0, &[2]), part(B, 0, &[0xFE])]))
        .unwrap_err();
    assert_eq!(err, CommandError::Rejected("预检拒绝".into()));
    assert_eq!(state(&w), before);
    assert!(w.poisoned().is_none());
    assert!(w.step().is_ok());
}

#[test]
fn replay_returns_original_receipts_and_conflicts_match_submit() {
    let mut w = world();
    let parts = vec![part(A, 0, &[2]), part(B, 0, &[5])];
    let first = w.submit_group(group(7, parts.clone())).unwrap();
    let after = state(&w);
    assert_eq!(w.submit_group(group(7, parts)), Ok(first.clone()));
    assert_eq!(state(&w), after);
    // 同号异负载、异预期修订都是冲突。
    assert_eq!(
        w.submit_group(group(7, vec![part(A, 0, &[3]), part(B, 0, &[5])])),
        Err(CommandError::Conflict)
    );
    assert_eq!(
        w.submit_group(group(7, vec![part(A, 1, &[2]), part(B, 0, &[5])])),
        Err(CommandError::Conflict)
    );
    // 与单条命令共用 (player, op) 空间。
    assert_eq!(
        w.submit(RawCmd {
            player: 1,
            op: 7,
            expected_revision: 0,
            target: A.into(),
            payload: vec![2],
        }),
        Err(CommandError::Conflict)
    );
    assert_eq!(state(&w), after);

    // 账本随存档保存，读档后仍回放原回执。
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut loaded = world();
    loaded.load(&mut store).unwrap();
    let parts = vec![part(A, 0, &[2]), part(B, 0, &[5])];
    assert_eq!(loaded.submit_group(group(7, parts)), Ok(first));
}

#[test]
fn failure_after_first_part_poisons_the_world() {
    let mut w = world();
    let err = w
        .submit_group(group(1, vec![part(A, 0, &[2]), part(B, 0, &[0xFF])]))
        .unwrap_err();
    let CommandError::Rejected(msg) = err else {
        panic!("应为 Rejected");
    };
    assert!(msg.contains("置毒"), "{msg}");
    // 第一部分已应用，这是被检测到的违约状态。
    assert_eq!(w.revision(A), Some(1));
    assert!(w.poisoned().is_some());

    let rejected = |r: Result<(), CommandError>| match r {
        Err(CommandError::Rejected(m)) => m.contains("置毒"),
        _ => false,
    };
    assert!(rejected(
        w.submit(RawCmd {
            player: 1,
            op: 9,
            expected_revision: 1,
            target: A.into(),
            payload: vec![1],
        })
        .map(|_| ())
    ));
    assert!(rejected(
        w.submit_group(group(10, vec![part(A, 1, &[1])]))
            .map(|_| ())
    ));
    assert!(matches!(w.step(), Err(RunError::Poisoned(_))));
    assert!(matches!(w.advance(5), Err(RunError::Poisoned(_))));
    assert!(w.save(&mut MemoryStore::default()).is_err());
}

#[test]
fn failure_of_first_part_does_not_poison() {
    let mut w = world();
    let err = w
        .submit_group(group(1, vec![part(A, 0, &[0xFF]), part(B, 0, &[1])]))
        .unwrap_err();
    assert_eq!(err, CommandError::Rejected("提交失败".into()));
    assert!(w.poisoned().is_none());
    assert_eq!((w.revision(A), w.revision(B)), (Some(0), Some(0)));
}
