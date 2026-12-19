//! 多联合步间提交、逆向跨阶段读拒绝、本地协同写修订、guard 与 steady 契约测试。
use mw_runtime::local::{Hook, LocalState, LocalWorld};
use mw_runtime::{
    BuildError, Builder, CommandError, Context, Module, ModuleSet, RawCmd, Stage, StateStore,
    SteadyContext, SteadySpan, System, Wake, WorldConfig,
};

const A: &str = "base:alpha";
const B: &str = "base:beta";
const C: &str = "base:gamma";
const D: &str = "base:delta";

#[derive(Clone, Copy)]
struct Node(
    &'static str,
    u64,
    Stage,
    &'static [&'static str],
    &'static [&'static str],
    bool,
    bool,
);
impl Node {
    const fn simple(name: &'static str, val: u64, idle: bool) -> Self {
        Self(name, val, Stage::Sim, &[], &[], idle, false)
    }
}
impl Module for Node {
    fn id(&self) -> &'static str {
        self.0
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(*self)
    }
}
impl System for Node {
    type Snapshot = u64;
    fn name(&self) -> &'static str {
        self.0
    }
    fn stage(&self) -> Stage {
        self.2
    }
    fn reads(&self) -> &[&'static str] {
        self.3
    }
    fn writes(&self) -> &[&'static str] {
        self.4
    }
    fn first_wake(&self) -> Wake {
        if self.5 {
            Wake::Idle
        } else {
            Wake::EveryTick
        }
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        self.1 += 1;
        ctx.changed();
        self.first_wake()
    }
    fn steady_span(&self, ctx: &SteadyContext<'_>) -> Option<SteadySpan> {
        self.6.then(|| SteadySpan {
            period_ms: ctx.tick_ms(),
            max_cycles: 10,
        })
    }
    fn steady_after(&self, ctx: &SteadyContext<'_>, ms: u64) -> Option<Self> {
        self.6.then(|| {
            Self(
                self.0,
                self.1 + ms / ctx.tick_ms(),
                self.2,
                self.3,
                self.4,
                self.5,
                self.6,
            )
        })
    }
    fn command(&mut self, _: u64, p: &[u8]) -> Result<Vec<u8>, String> {
        self.1 += u64::from(*p.first().ok_or("缺少负载")?);
        Ok(self.1.to_le_bytes().to_vec())
    }
    fn snapshot(&self) -> u64 {
        self.1
    }
    fn save(&self) -> Vec<u8> {
        self.1.to_le_bytes().to_vec()
    }
    fn restore(&self, _: u32, b: &[u8]) -> Result<Self, String> {
        let v = u64::from_le_bytes(b.try_into().map_err(|_| "字节无效")?);
        Ok(Self(self.0, v, self.2, self.3, self.4, self.5, self.6))
    }
}

fn raw(op: u64, expected_revision: u64, target: &str, payload: Vec<u8>) -> RawCmd {
    RawCmd {
        player: 1,
        op,
        expected_revision,
        target: target.into(),
        payload,
    }
}

#[test]
fn multi_joint_between_ticks_settles_all_atomically_and_wakes_idle_peer() {
    let mut set = ModuleSet::new();
    set.add(Node::simple(A, 1, false))
        .add(Node::simple(B, 0, false))
        .add(Node::simple(C, 0, true))
        .add(Node::simple(D, 5, true));
    set.coordinate(A, B, |a: &mut Node, b: &mut Node, _| {
        a.1 += 10;
        b.1 += a.1;
        (true, true)
    });
    set.coordinate(A, C, |a: &mut Node, c: &mut Node, _| {
        a.1 += 100;
        c.1 += a.1;
        (true, true)
    });
    set.coordinate(A, D, |_: &mut Node, _: &mut Node, _| (false, false));

    let mut world = set.build(WorldConfig::default()).unwrap();
    world.advance(25).unwrap();
    let before = world.digest();
    let (ra, rb, rc, rd) = (
        world.revision(A).unwrap(),
        world.revision(B).unwrap(),
        world.revision(C).unwrap(),
        world.revision(D).unwrap(),
    );
    assert!(matches!(
        world.submit(raw(1, ra, A, vec![])),
        Err(CommandError::Rejected(_))
    ));
    assert_eq!(world.digest(), before);

    world.submit(raw(2, ra, A, vec![2])).unwrap();
    assert_eq!(world.snapshot_of::<u64>(A), Some((ra + 1, &113)));
    assert_eq!(world.snapshot_of::<u64>(B), Some((rb + 1, &11)));
    assert_eq!(world.snapshot_of::<u64>(C), Some((rc + 1, &111)));
    assert_eq!(world.snapshot_of::<u64>(D), Some((rd, &5)));
    // 50ms 时先执行联合结算（A: 113+10+100=223, C: 111+223=334），再执行 A/B/C 各自的 tick（C: 335）。
    assert_eq!(world.advance(25).unwrap().systems_run, 3);
    assert_eq!(world.snapshot_of::<u64>(C).map(|(_, v)| *v), Some(335));
    assert_eq!(world.snapshot_of::<u64>(D).map(|(_, v)| *v), Some(5));
}

#[test]
fn schedule_rejects_reverse_cross_stage_read() {
    let mut shared = ModuleSet::new();
    shared
        .add(Node(
            "base:e",
            0,
            Stage::PreSim,
            &["res"],
            &[],
            false,
            false,
        ))
        .add(Node("base:l", 0, Stage::Sim, &[], &["res"], false, false));
    assert_eq!(
        shared.build(WorldConfig::default()).err(),
        Some(BuildError::Cycle(vec!["base:e".into(), "base:l".into()]))
    );
    let mut by_name = ModuleSet::new();
    by_name
        .add(Node(
            "base:c",
            0,
            Stage::Commands,
            &["base:p"],
            &[],
            false,
            false,
        ))
        .add(Node("base:p", 0, Stage::PostSim, &[], &[], false, false));
    assert_eq!(
        by_name.build(WorldConfig::default()).err(),
        Some(BuildError::Cycle(vec!["base:c".into(), "base:p".into()]))
    );
}

#[test]
fn local_world_edit_and_submit_bump_cowritten_revisions() {
    const M: &str = "base:mill";
    const P: &str = "base:power";
    const L: &str = "base:belt";
    const O: &str = "base:other";
    #[derive(Default)]
    struct Plant(u64);
    impl LocalState for Plant {
        type Frame<'a> = ();
        type View = u64;
        fn hooks() -> Vec<Hook<Self>> {
            vec![
                Hook(M, Stage::Sim, |_, _, _| false),
                Hook(P, Stage::PreSim, |_, _, _| false),
                Hook(L, Stage::PostSim, |_, _, _| false),
                Hook(O, Stage::Sim, |_, _, _| false),
            ]
        }
        fn writes(id: &str) -> &'static [&'static str] {
            if id == M {
                &[P, L]
            } else {
                &[]
            }
        }
        fn command(&mut self, cmd: &RawCmd, _: u64) -> Result<Vec<u8>, String> {
            let [n] = cmd.payload.as_slice() else {
                return Err("负载错误".into());
            };
            self.0 += u64::from(*n);
            Ok(vec![*n])
        }
        fn view(&self, _: u64) -> u64 {
            self.0
        }
        fn save_domains(&mut self, _: &mut dyn StateStore) -> Vec<String> {
            Vec::new()
        }
    }
    let mut w = LocalWorld::new(Plant::default(), 0).unwrap();
    w.edit(M).unwrap().0 += 1;
    assert_eq!(
        [M, P, L, O].map(|k| w.revision(k)),
        [Some(1), Some(1), Some(1), Some(0)]
    );
    assert!(matches!(
        w.submit(raw(1, 1, M, vec![])),
        Err(CommandError::Rejected(_))
    ));
    assert_eq!([P, L].map(|k| w.revision(k)), [Some(1), Some(1)]);
    w.submit(raw(2, 1, M, vec![4])).unwrap();
    assert_eq!(
        [M, P, L, O].map(|k| w.revision(k)),
        [Some(2), Some(2), Some(2), Some(0)]
    );
}

#[test]
fn guard_and_steady_contracts() {
    let mut set = ModuleSet::new();
    set.add(Node::simple(A, 0, true))
        .add(Node::simple(B, 0, true));
    set.guard(|w, cmd| {
        if cmd.target == A && w.snapshot_of::<u64>(B).is_some_and(|(_, &v)| v > 0) {
            return Err("B 已激活".into());
        }
        Ok(())
    });
    let mut w = set.build(WorldConfig::default()).unwrap();
    let receipt = w.submit(raw(1, 0, A, vec![3])).unwrap();
    w.submit(raw(2, 0, B, vec![1])).unwrap();
    assert_eq!(w.submit(raw(1, 0, A, vec![3])), Ok(receipt));
    let before = w.digest();
    assert_eq!(
        w.submit(raw(3, 1, A, vec![5])),
        Err(CommandError::Rejected("B 已激活".into()))
    );
    assert_eq!(w.digest(), before);

    let lin = Node("base:lin", 0, Stage::Sim, &[], &[], false, true);
    let mut s1 = ModuleSet::new();
    s1.add(lin);
    let mut skipped = s1.build(WorldConfig::default()).unwrap();
    let mut stepped = s1.build(WorldConfig::default()).unwrap();
    let span = SteadySpan {
        period_ms: 50,
        max_cycles: 10,
    };
    assert_eq!(skipped.steady_span(), Some(span));
    let d0 = skipped.digest();
    assert!(!skipped.skip_steady(0) && !skipped.skip_steady(75) && !skipped.skip_steady(550));
    assert_eq!(skipped.digest(), d0);
    assert!(skipped.skip_steady(250));
    stepped.advance(250).unwrap();
    assert_eq!(skipped.digest(), stepped.digest());
    assert_eq!(skipped.snapshot_of::<u64>("base:lin"), Some((5, &5)));

    let mut joined = ModuleSet::new();
    joined.add(lin).add(Node::simple(B, 0, true));
    joined.coordinate("base:lin", B, |_: &mut Node, _: &mut Node, _| {
        (false, false)
    });
    assert_eq!(
        joined.build(WorldConfig::default()).unwrap().steady_span(),
        None
    );
}
