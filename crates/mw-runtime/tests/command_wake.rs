//! 在两次固定步之间提交命令，精确预约、取消、重放和读档。
use mw_runtime::{
    BuildError, Builder, Context, MemoryStore, Module, ModuleSet, RawCmd, System, Wake, WorldConfig,
};

struct Timer(u8);
impl Module for Timer {
    fn id(&self) -> &'static str {
        "base:timer"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(Timer(0))
    }
}
impl System for Timer {
    type Snapshot = u8;
    fn name(&self) -> &'static str {
        self.id()
    }
    fn first_wake(&self) -> Wake {
        Wake::Idle
    }
    fn tick(&mut self, c: &mut Context<'_>) -> Wake {
        self.0 = 0;
        c.changed();
        Wake::Idle
    }
    fn snapshot(&self) -> u8 {
        self.0
    }
    fn command(&mut self, _: u64, bytes: &[u8]) -> Result<Vec<u8>, String> {
        self.0 = *bytes.first().ok_or("缺少延时")?;
        Ok(vec![])
    }
    fn command_as(&mut self, player: u64, t: u64, bytes: &[u8]) -> Result<Vec<u8>, String> {
        if player != 1 {
            return Err("玩家无权设置计时器".into());
        }
        self.command(t, bytes)
    }
    fn wake_after_command(&self, t: u64) -> Option<Wake> {
        Some(if self.0 == 0 {
            Wake::Idle
        } else {
            Wake::At(t + u64::from(self.0))
        })
    }
    fn save(&self) -> Vec<u8> {
        vec![self.0]
    }
    fn restore(&self, _: u32, bytes: &[u8]) -> Result<Self, String> {
        Ok(Self(bytes[0]))
    }
}

#[test]
fn deadline_survives_restore_and_retry() {
    let cmd = |n, d| RawCmd {
        player: 1,
        op: n,
        expected_revision: n - 1,
        target: "base:timer".into(),
        payload: vec![d],
    };
    let mut set = ModuleSet::new();
    set.add(Timer(0));
    let mut w = set.build(WorldConfig::default()).unwrap();
    w.advance(7).unwrap();
    let mut spoofed = cmd(1, 90);
    spoofed.player = 2;
    assert!(w.submit(spoofed).is_err());
    assert_eq!(w.next_wake_ms(), None);
    w.submit(cmd(1, 90)).unwrap();
    w.submit(cmd(2, 0)).unwrap();
    assert_eq!(w.next_wake_ms(), None);
    w.submit(cmd(3, 20)).unwrap();
    w.submit(cmd(4, 11)).unwrap();
    w.advance(10).unwrap();
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut restored = set.build(WorldConfig::default()).unwrap();
    restored.load(&mut store).unwrap();
    restored.submit(cmd(4, 11)).unwrap();
    assert_eq!(restored.next_wake_ms(), Some(18));
    assert_eq!(restored.advance(1).unwrap().systems_run, 1);
    assert_eq!(restored.snapshot::<u8>(), Some((5, &0)));
    assert_eq!(restored.next_wake_ms(), None);
}
