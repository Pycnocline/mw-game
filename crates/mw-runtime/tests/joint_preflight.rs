//! 观察联合命令的复制次数、校验顺序和候选回滚。计数仅供测试，不参与状态。
use mw_runtime::{
    BuildError, Builder, CommandError, Context, Module, ModuleSet, RawCmd, System, Wake, World,
    WorldConfig,
};
use std::sync::{Arc, Mutex};

const A: &str = "base:alpha";
const B: &str = "base:beta";
const C: &str = "base:gamma";

type Trace = Arc<Mutex<Vec<(&'static str, &'static str)>>>;

#[derive(Clone)]
struct Counter {
    name: &'static str,
    value: u8,
    trace: Trace,
}

impl Counter {
    fn mark(&self, event: &'static str) {
        self.trace.lock().unwrap().push((self.name, event));
    }

    fn settle(left: &mut Self, right: &mut Self, _: u64) -> (bool, bool) {
        left.mark("settle");
        left.value += 1;
        right.value += 10;
        (true, true)
    }

    fn amount(bytes: &[u8]) -> Result<u8, String> {
        match bytes {
            [n] => Ok(*n),
            _ => Err("缺少数量".into()),
        }
    }
}

impl Module for Counter {
    fn id(&self) -> &'static str {
        self.name
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(self.clone())
    }
}

impl System for Counter {
    type Snapshot = u8;
    fn name(&self) -> &'static str {
        self.name
    }
    fn first_wake(&self) -> Wake {
        Wake::Idle
    }
    fn tick(&mut self, _: &mut Context<'_>) -> Wake {
        Wake::Idle
    }
    fn snapshot(&self) -> u8 {
        self.value
    }
    fn save(&self) -> Vec<u8> {
        self.mark("save");
        vec![self.value]
    }
    fn restore(&self, _: u32, bytes: &[u8]) -> Result<Self, String> {
        self.mark("restore");
        Ok(Self {
            value: bytes[0],
            ..self.clone()
        })
    }
    fn preflight_command(&self, player: u64, now: u64, bytes: &[u8]) -> Result<(), String> {
        self.mark("check");
        assert_eq!((player, now), (7, 25));
        Self::amount(bytes).map(drop)
    }
    fn command_as(&mut self, player: u64, _: u64, bytes: &[u8]) -> Result<Vec<u8>, String> {
        self.mark("apply");
        assert_eq!(player, 7);
        if Self::amount(bytes)? != self.value {
            return Err("结算后数量不符".into());
        }
        self.value += 1;
        Ok(vec![self.value])
    }
}

fn setup(enabled: bool) -> (World, Trace) {
    let trace = Trace::default();
    let mut modules = ModuleSet::new();
    for name in [A, B, C] {
        modules.add(Counter {
            name,
            value: 0,
            trace: trace.clone(),
        });
    }
    modules.guard(|_, c| {
        if c.player == 7 {
            Ok(())
        } else {
            Err("无权操作".into())
        }
    });
    modules.coordinate(A, B, Counter::settle);
    modules.coordinate(B, C, Counter::settle);
    if !enabled {
        modules.disable(A);
        modules.disable(C);
    }
    let world = modules.build(WorldConfig::default()).unwrap();
    trace.lock().unwrap().clear();
    (world, trace)
}

fn cmd(payload: &[u8]) -> RawCmd {
    RawCmd {
        player: 7,
        op: 1,
        expected_revision: 0,
        target: B.into(),
        payload: payload.into(),
    }
}

fn reject(msg: &str) -> CommandError {
    CommandError::Rejected(msg.into())
}

#[test]
fn malformed_payload_skips_all_copies_and_late_rejection_rolls_back_every_peer() {
    let (mut w, trace) = setup(true);
    w.advance(25).unwrap();
    let state = |w: &World| {
        let views = [A, B, C].map(|name| w.snapshot_of::<u8>(name).map(|(r, &v)| (r, v)));
        (w.digest(), w.next_wake_ms(), views)
    };
    let before = state(&w);
    trace.lock().unwrap().clear();
    assert_eq!(w.submit(cmd(&[])), Err(reject("缺少数量")));
    assert_eq!(*trace.lock().unwrap(), [(B, "check")]);
    assert_eq!(state(&w), before);

    trace.lock().unwrap().clear();
    assert_eq!(w.submit(cmd(&[0])), Err(reject("结算后数量不符")));
    assert_eq!(
        *trace.lock().unwrap(),
        [
            (B, "check"),
            (A, "save"),
            (A, "restore"),
            (B, "save"),
            (B, "restore"),
            (C, "save"),
            (C, "restore"),
            (A, "settle"),
            (B, "settle"),
            (B, "apply"),
        ]
    );
    assert_eq!(state(&w), before);

    // B 作为第一组的对端加 10，作为第二组的主系统加 1，正式命令再加 1。
    let receipt = w.submit(cmd(&[11])).unwrap();
    assert_eq!(receipt.output, [12]);
    assert_eq!(state(&w).2, [Some((1, 1)), Some((1, 12)), Some((1, 10))]);

    trace.lock().unwrap().clear();
    assert_eq!(w.submit(cmd(&[11])), Ok(receipt));
    assert_eq!(w.submit(cmd(&[])), Err(CommandError::Conflict));
    assert!(matches!(
        w.submit(RawCmd { op: 2, ..cmd(&[]) }),
        Err(CommandError::Stale { .. })
    ));
    assert_eq!(
        w.submit(RawCmd {
            player: 8,
            expected_revision: 1,
            ..cmd(&[])
        }),
        Err(reject("无权操作"))
    );
    assert!(trace.lock().unwrap().is_empty());
}

#[test]
fn aligned_or_inactive_joints_still_validate_in_the_command_itself() {
    for (enabled, now) in [(true, 0), (false, 25)] {
        let (mut w, trace) = setup(enabled);
        w.advance(now).unwrap();
        assert_eq!(w.submit(cmd(&[])), Err(reject("缺少数量")));
        assert_eq!(*trace.lock().unwrap(), [(B, "apply")]);
    }
}
