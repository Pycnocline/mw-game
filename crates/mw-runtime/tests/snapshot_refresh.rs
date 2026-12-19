//! 仅连续发布复用独占快照。外部持有的副本、联合替换和读档必须彼此隔离。
use mw_runtime::{
    BuildError, Builder, Context, MemoryStore, Module, ModuleSet, RawCmd, System, Wake, World,
    WorldConfig,
};
use std::sync::Arc;

const A: &str = "base:snapshot_a";
const B: &str = "base:snapshot_b";

#[derive(Clone, Copy)]
struct Counter(&'static str, u8);

impl Module for Counter {
    fn id(&self) -> &'static str {
        self.0
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(*self)
    }
}

impl System for Counter {
    type Snapshot = Arc<u8>;
    fn name(&self) -> &'static str {
        self.0
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        self.1 += 1;
        ctx.changed();
        Wake::EveryTick
    }
    fn command(&mut self, _: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        self.1 = *payload.first().ok_or("缺少数值")?;
        Ok(Vec::new())
    }
    fn snapshot(&self) -> Self::Snapshot {
        Arc::new(self.1)
    }
    fn refresh_snapshot(&mut self, previous: &mut Self::Snapshot) {
        *Arc::make_mut(previous) = self.1;
    }
    fn save(&self) -> Vec<u8> {
        vec![self.1]
    }
    fn restore(&self, _: u32, bytes: &[u8]) -> Result<Self, String> {
        Ok(Self(self.0, *bytes.first().ok_or("存档为空")?))
    }
}

fn view(world: &World) -> &Arc<u8> {
    world.snapshot_of::<Arc<u8>>(A).unwrap().1
}

fn set(world: &mut World, op: u64, value: u8) {
    world
        .submit(RawCmd {
            player: 1,
            op,
            target: A.to_owned(),
            expected_revision: world.revision(A).unwrap(),
            payload: vec![value],
        })
        .unwrap();
}

#[test]
fn commands_and_ticks_refresh_but_new_instances_publish_fresh_views() {
    let mut modules = ModuleSet::new();
    modules.add(Counter(A, 0)).add(Counter(B, 0));
    modules.coordinate(A, B, |_: &mut Counter, _: &mut Counter, _| (false, false));
    let mut w = modules.build(WorldConfig::default()).unwrap();
    let first = Arc::as_ptr(view(&w));
    set(&mut w, 1, 4);
    assert_eq!(first, Arc::as_ptr(view(&w)));
    w.step().unwrap();
    assert_eq!(first, Arc::as_ptr(view(&w)));
    let held = view(&w).clone();
    set(&mut w, 2, 10);
    assert_eq!(*held, 5);
    assert_eq!(**view(&w), 10);

    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    w.advance(1).unwrap();
    let before = Arc::as_ptr(view(&w));
    let (revision, other) = w.snapshot_of::<Arc<u8>>(B).unwrap();
    let other = Arc::as_ptr(other);
    set(&mut w, 3, 20);
    let (next, replaced) = w.snapshot_of::<Arc<u8>>(B).unwrap();
    assert_eq!(revision, next);
    assert_eq!(other, Arc::as_ptr(replaced));
    assert_ne!(before, Arc::as_ptr(view(&w)));
    assert_eq!(**view(&w), 20);

    w.step().unwrap();
    let (_, published) = w.snapshot_of::<Arc<u8>>(B).unwrap();
    assert_ne!(other, Arc::as_ptr(published));
    let before = Arc::as_ptr(view(&w));
    w.load(&mut store).unwrap();
    assert_ne!(before, Arc::as_ptr(view(&w)));
    assert_eq!(**view(&w), 10);
    assert_eq!(*held, 5);
}
