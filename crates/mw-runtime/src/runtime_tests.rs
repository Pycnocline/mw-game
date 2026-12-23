//! 包内单元测试：覆盖 `joint` 校验与调度、`steady` 跳算证明及 `guard` 命令门控。

use crate::joint::{self, next_due};
use crate::{
    BuildError, Builder, CommandError, Context, Module, ModuleSet, RawCmd, SteadyContext,
    SteadySpan, System, Wake, World, WorldConfig,
};

struct Counter {
    name: &'static str,
    value: u64,
    wake: Wake,
    steady_period: Option<u64>,
    steady_cycles: u64,
    dirty_on_cmd: bool,
}

impl System for Counter {
    type Snapshot = u64;
    fn name(&self) -> &'static str {
        self.name
    }
    fn first_wake(&self) -> Wake {
        self.wake
    }
    fn tick(&mut self, _ctx: &mut Context) -> Wake {
        self.value += 1;
        self.wake
    }
    fn snapshot(&self) -> u64 {
        self.value
    }
    fn save(&self) -> Vec<u8> {
        self.value.to_le_bytes().to_vec()
    }
    fn restore(&self, _v: u32, bytes: &[u8]) -> Result<Self, String> {
        let arr: [u8; 8] = bytes.try_into().map_err(|_| "bad len")?;
        Ok(Self {
            value: u64::from_le_bytes(arr),
            ..*self
        })
    }
    fn command(&mut self, _now: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        if payload == b"add" {
            self.value += 10;
            self.dirty_on_cmd = true;
            Ok(self.value.to_le_bytes().to_vec())
        } else {
            Err("unknown".into())
        }
    }
    fn steady_span(&self, _ctx: &SteadyContext) -> Option<SteadySpan> {
        self.steady_period.map(|period_ms| SteadySpan {
            period_ms,
            max_cycles: self.steady_cycles,
        })
    }
    fn steady_after(&self, _ctx: &SteadyContext<'_>, ms: u64) -> Option<Self> {
        let period = self.steady_period?;
        Some(Self {
            value: self.value + ms / period,
            ..*self
        })
    }
}

struct PairMod {
    first: (&'static str, Wake, Option<u64>, u64),
    second: Option<(&'static str, Wake, Option<u64>, u64)>,
}

impl Module for PairMod {
    fn id(&self) -> &'static str {
        "base:test"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let make = |(name, wake, period, cycles)| Counter {
            name,
            value: 0,
            wake,
            steady_period: period,
            steady_cycles: cycles,
            dirty_on_cmd: false,
        };
        b.system(make(self.first))?;
        if let Some(s) = self.second {
            b.system(make(s))?;
        }
        Ok(())
    }
}

fn reject_even_add(world: &World, cmd: &RawCmd) -> Result<(), String> {
    if cmd.payload == b"add" && world.now_ms() % 2 == 0 {
        return Err("blocked on even ms".into());
    }
    Ok(())
}

#[test]
fn joint_validates_same_side_and_type_mismatch() {
    struct Other;
    impl System for Other {
        type Snapshot = ();
        fn name(&self) -> &'static str {
            "base:other"
        }
        fn first_wake(&self) -> Wake {
            Wake::Idle
        }
        fn tick(&mut self, _: &mut Context) -> Wake {
            Wake::Idle
        }
        fn snapshot(&self) {}
        fn save(&self) -> Vec<u8> {
            Vec::new()
        }
        fn restore(&self, _version: u32, _: &[u8]) -> Result<Self, String> {
            Ok(Self)
        }
    }
    let mut self_joint = ModuleSet::new();
    self_joint
        .add(PairMod {
            first: ("base:a", Wake::EveryTick, None, 0),
            second: None,
        })
        .coordinate::<Counter, Counter>("base:a", "base:a", |_, _, _| (false, false));
    assert!(matches!(
        self_joint.build(WorldConfig::default()),
        Err(BuildError::Invalid(_))
    ));

    let mut wrong_type = ModuleSet::new();
    wrong_type
        .add(PairMod {
            first: ("base:a", Wake::EveryTick, None, 0),
            second: Some(("base:b", Wake::EveryTick, None, 0)),
        })
        .coordinate::<Counter, Other>("base:a", "base:b", |_, _, _| (false, false));
    assert!(matches!(
        wrong_type.build(WorldConfig::default()),
        Err(BuildError::Invalid(_))
    ));
}

#[test]
fn joint_next_due_handles_wake_variants() {
    assert_eq!(next_due(None, Some(120), 50, 50), Some(120));
    assert_eq!(next_due(None, None, 50, 50), Some(100));
    assert_eq!(next_due(Some(Wake::Idle), Some(120), 50, 50), None);
    assert_eq!(next_due(Some(Wake::EveryTick), None, 60, 50), Some(100));
    assert_eq!(next_due(Some(Wake::At(80)), None, 50, 50), Some(80));
    assert_eq!(next_due(Some(Wake::At(50)), None, 50, 50), Some(51));
    assert_eq!(next_due(Some(Wake::At(10)), None, 50, 50), Some(51));
}

#[test]
fn joint_between_ticks_rejects_atomically_and_commits_both_sides() {
    let mut set = ModuleSet::new();
    set.add(PairMod {
        first: ("base:a", Wake::EveryTick, None, 0),
        second: Some(("base:b", Wake::Idle, None, 0)),
    })
    .coordinate::<Counter, Counter>("base:a", "base:b", |a, b, _| {
        b.value += 1;
        a.value += 1;
        (true, true)
    });
    let mut w = set.build(WorldConfig::default()).unwrap();
    w.advance(25).unwrap();
    let bad = RawCmd {
        target: "base:a".into(),
        player: 1,
        op: 1,
        expected_revision: w.revision("base:a").unwrap(),
        payload: b"nope".to_vec(),
    };
    let before = w.digest();
    assert!(matches!(w.submit(bad), Err(CommandError::Rejected(_))));
    assert_eq!(w.digest(), before);

    let ok = RawCmd {
        target: "base:a".into(),
        player: 1,
        op: 2,
        expected_revision: w.revision("base:a").unwrap(),
        payload: b"add".to_vec(),
    };
    w.submit(ok).unwrap();
    assert_eq!(w.revision("base:b"), Some(1));
    // 推进到 50ms 触发 joint::run，b 到期后按 dirty 路径在 tick 结束发布。
    w.advance(25).unwrap();
    assert_eq!(w.revision("base:b"), Some(2));
    // 构造未曾被命令唤醒的空闲对端，直接走 joint::run 的立即发布分支。
    let mut idle_set = ModuleSet::new();
    idle_set
        .add(PairMod {
            first: ("base:a", Wake::EveryTick, None, 0),
            second: Some(("base:b", Wake::Idle, None, 0)),
        })
        .coordinate::<Counter, Counter>("base:a", "base:b", |a, b, _| {
            a.value += 1;
            b.value += 1;
            (true, true)
        });
    let mut iw = idle_set.build(WorldConfig::default()).unwrap();
    joint::run(&mut iw, 50);
    assert_eq!(iw.revision("base:b"), Some(1));
}

#[test]
fn steady_computes_common_period_and_rejects_joints_and_bad_spans() {
    let mut set = ModuleSet::new();
    set.add(PairMod {
        first: ("base:a", Wake::EveryTick, Some(100), 4),
        second: Some(("base:b", Wake::EveryTick, Some(150), 3)),
    });
    let mut w = set.build(WorldConfig::default()).unwrap();
    let span = w.steady_span().unwrap();
    // lcm(50, 100, 150) = 300; min(400, 450) = 400 -> 1 完整周期。
    assert_eq!(
        span,
        SteadySpan {
            period_ms: 300,
            max_cycles: 1
        }
    );
    assert!(!w.skip_steady(100));
    assert!(!w.skip_steady(600));
    assert!(w.skip_steady(300));
    assert_eq!(w.now_ms(), 300);

    // 挂载联合结算后 steady_span 必须返回 None。
    let mut with_joint = ModuleSet::new();
    with_joint
        .add(PairMod {
            first: ("base:a", Wake::EveryTick, Some(50), 10),
            second: Some(("base:b", Wake::EveryTick, Some(50), 10)),
        })
        .coordinate::<Counter, Counter>("base:a", "base:b", |_, _, _| (false, false));
    assert!(with_joint
        .build(WorldConfig::default())
        .unwrap()
        .steady_span()
        .is_none());

    // 尚未到期的定时器限制跳算上界，不会跨过它。
    let mut delayed = ModuleSet::new();
    delayed.add(PairMod {
        first: ("base:a", Wake::EveryTick, Some(50), 20),
        second: Some(("base:b", Wake::At(180), Some(50), 20)),
    });
    let w = delayed.build(WorldConfig::default()).unwrap();
    assert_eq!(
        w.steady_span(),
        Some(SteadySpan {
            period_ms: 50,
            max_cycles: 3
        })
    );
}

#[test]
fn guard_rejects_new_commands_but_replays_committed_receipt() {
    let mut set = ModuleSet::new();
    set.add(PairMod {
        first: ("base:a", Wake::EveryTick, None, 0),
        second: None,
    })
    .guard(reject_even_add);
    let mut w = set.build(WorldConfig::default()).unwrap();
    let blocked = RawCmd {
        target: "base:a".into(),
        player: 1,
        op: 1,
        expected_revision: 0,
        payload: b"add".to_vec(),
    };
    assert!(matches!(w.submit(blocked), Err(CommandError::Rejected(_))));
    w.advance(1).unwrap();
    let allowed = RawCmd {
        target: "base:a".into(),
        player: 1,
        op: 2,
        expected_revision: 0,
        payload: b"add".to_vec(),
    };
    let receipt = w.submit(allowed.clone()).unwrap();
    // 推进到偶数毫秒后重放已提交命令仍直接返回原回执，不受 guard 阻拦。
    w.advance(1).unwrap();
    assert_eq!(w.submit(allowed), Ok(receipt));
}
