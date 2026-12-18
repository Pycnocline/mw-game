//! 验证命令去重、快照、跨线程分段时间和禁用恢复。
use mw_mod_chronicle::{ChronicleModule, ChronicleSnapshot, CHRONICLE_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};

fn world(threads: usize) -> World {
    ModuleSet::new()
        .add(ChronicleModule)
        .build(WorldConfig {
            threads,
            ..Default::default()
        })
        .unwrap()
}
fn run(w: &mut World, player: u64, op: u64, cmd: &str) -> bool {
    let c = RawCmd {
        target: CHRONICLE_ID.into(),
        player,
        op,
        expected_revision: w.snapshot::<ChronicleSnapshot>().unwrap().0,
        payload: cmd.as_bytes().to_vec(),
    };
    let Ok(r) = w.submit(c.clone()) else {
        return false;
    };
    assert_eq!(w.submit(c).unwrap(), r);
    true
}
fn snap(w: &World) -> &ChronicleSnapshot {
    w.snapshot::<ChronicleSnapshot>().unwrap().1
}
fn compare(commands: &[(u64, &str)], split: u64, end: u64) -> World {
    let mut first: Option<World> = None;
    for threads in [1, 2, 4, 8] {
        let mut w = world(threads);
        for (i, &(player, cmd)) in commands.iter().enumerate() {
            assert!(run(&mut w, player, i as u64 + 1, cmd), "{cmd}");
        }
        if threads == 1 {
            w.advance(end).unwrap();
        } else {
            w.advance(split).unwrap();
            let mut store = MemoryStore::default();
            w.save(&mut store).unwrap();
            let mut off = ModuleSet::new()
                .add(ChronicleModule)
                .disable(CHRONICLE_ID)
                .build(WorldConfig::default())
                .unwrap();
            off.load(&mut store).unwrap();
            off.save(&mut store).unwrap();
            off.step().unwrap();
            let mut b = world(threads);
            b.load(&mut store).unwrap();
            assert_eq!(w.digest(), b.digest());
            b.advance(end - split).unwrap();
            w = b;
        }
        if let Some(reference) = &first {
            assert_eq!(w.digest(), reference.digest());
        } else {
            first = Some(w);
        }
    }
    first.unwrap()
}

fn reply(w: &mut World, player: u64, op: u64, cmd: &str) -> Vec<u8> {
    w.submit(RawCmd {
        player,
        op,
        target: CHRONICLE_ID.into(),
        expected_revision: w.snapshot::<ChronicleSnapshot>().unwrap().0,
        payload: cmd.as_bytes().to_vec(),
    })
    .unwrap()
    .output
}
#[test]
fn pending_delivery_survives_restart_and_ack_is_idempotent() {
    let mut w = compare(
        &[
            (0, "base 1 workshop 1"),
            (0, "anchor 1 1"),
            (0, "record 1 1 2 3 base:stone"),
            (0, "stock 1 base:wire 42"),
            (0, "notify 1 1 lost 1"),
            (1, "!库存 base:wire workshop"),
            (0, "notify 1 1 lost 1"),
        ],
        4123,
        6000,
    );
    let ch = &snap(&w).bases[&1];
    assert_eq!(ch.changes, 1);
    assert_eq!(ch.last_delivery, 1);
    assert_eq!(ch.pending[&1], 2);
    assert!(run(&mut w, 0, 8, "ack 1 1"));
    assert!(run(&mut w, 0, 9, "ack 1 1"));
    w.advance(120000).unwrap();
    assert!(snap(&w).bases[&1].pending.is_empty());
    assert_eq!(snap(&w).bases[&1].expired, 0);
}
#[test]
fn external_rights_and_host_history_do_not_cross_channels() {
    let mut w = world(1);
    assert!(run(&mut w, 0, 1, "base 1 workshop 1"));
    assert!(run(&mut w, 0, 2, "stock 1 base:wire 42"));
    assert!(run(&mut w, 0, 3, "anchor 1 91"));
    assert_eq!(reply(&mut w, 1, 1, "!库存 base:wire workshop"), b"42");
    let before = w.digest();
    for (op, s) in [
        "!关机 workshop",
        "!库存 base:wire workshop\n!基地 workshop",
        "history 1 0 500",
        "grant 1 2",
        "ack 1 1",
        "stock 1 base:wire 1",
    ]
    .iter()
    .enumerate()
    {
        assert!(!run(&mut w, 1, op as u64 + 2, s));
    }
    assert!(!run(&mut w, 2, 1, "!基地 workshop"));
    assert_eq!(w.digest(), before);
    assert!(run(&mut w, 0, 4, "grant 1 2"));
    assert!(run(&mut w, 2, 2, "!基地 workshop"));
    assert!(run(&mut w, 0, 5, "revoke 1 2"));
    assert!(!run(&mut w, 2, 3, "!基地 workshop"));
    w.advance(20).unwrap();
    assert!(run(&mut w, 0, 6, "record 1 1 2 3 base:stone"));
    assert!(run(&mut w, 0, 7, "record 1 1 2 3 base:glass"));
    let bytes = reply(&mut w, 0, 8, "rebuild 1 20");
    let mut r = mw_runtime::Reader::new(&bytes);
    assert_eq!(r.u64(), Ok(0));
    assert_eq!(r.u64(), Ok(91));
    assert_eq!(r.u32(), Ok(1));
    assert_eq!(r.u64(), Ok(20));
    assert_eq!((r.i32(), r.i32(), r.i32()), (Ok(1), Ok(2), Ok(3)));
    assert_eq!(r.str().unwrap(), "base:glass");
    assert!(r.is_empty());
}
#[test]
fn over_capacity_yields_one_summary_and_retry_budget_is_bounded() {
    let mut w = world(1);
    assert!(run(&mut w, 0, 1, "base 1 workshop 1"));
    for i in 1..=25 {
        assert!(run(&mut w, 0, i + 1, &format!("notify 1 {i} done 1")))
    }
    assert!(!run(&mut w, 0, 27, "notify 1 25 full 1"));
    w.advance(3000).unwrap();
    assert_eq!(snap(&w).bases[&1].last_delivery, 20);
    w.advance(3000).unwrap();
    assert_eq!(snap(&w).bases[&1].last_delivery, 21);
    w.advance(100000).unwrap();
    let c = &snap(&w).bases[&1];
    assert!(c.pending.is_empty());
    assert_eq!(c.expired, 21);
}
use mw_mod_chronicle::{ChronicleChanged, Delivery};
use mw_runtime::{BuildError, Builder, Context, Module, Stage, System, Wake};
#[derive(Default)]
struct Subscriber(Vec<Delivery>, usize);
impl System for Subscriber {
    type Snapshot = (Vec<Delivery>, usize);
    fn name(&self) -> &'static str {
        "base:chronicle_subscriber"
    }
    fn stage(&self) -> Stage {
        Stage::PostSim
    }
    fn first_wake(&self) -> Wake {
        Wake::At(1)
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        self.0
            .extend(ctx.events::<Delivery>().map(|(_, e)| e.clone()));
        self.1 += ctx.events::<ChronicleChanged>().count();
        ctx.changed();
        Wake::EveryTick
    }
    fn snapshot(&self) -> Self::Snapshot {
        (self.0.clone(), self.1)
    }
    fn save(&self) -> Vec<u8> {
        vec![]
    }
    fn restore(&self, _: u32, _: &[u8]) -> Result<Self, String> {
        Ok(Self::default())
    }
}
struct Subscribe;
impl Module for Subscribe {
    fn id(&self) -> &'static str {
        "base:chronicle_subscriber"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(Subscriber::default())
    }
}
#[test]
fn subscribers_receive_stable_sequence_and_attempt() {
    let mut w = ModuleSet::new()
        .add(ChronicleModule)
        .add(Subscribe)
        .build(WorldConfig::default())
        .unwrap();
    assert!(run(&mut w, 0, 1, "base 1 garage 1"));
    assert!(run(&mut w, 0, 2, "record 1 2 4 7 base:stone"));
    assert!(run(&mut w, 0, 3, "notify 1 1 starved 7"));
    w.advance(6000).unwrap();
    let (messages, changes) = w.snapshot::<(Vec<Delivery>, usize)>().unwrap().1;
    assert_eq!(*changes, 1);
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0].seq, messages[1].seq);
    assert_eq!(messages[0].text, messages[1].text);
    assert!(messages[0].text.contains("7 台机器"));
    assert_eq!(messages[1].attempt, 2);
}
