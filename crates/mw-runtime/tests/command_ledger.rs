//! 命令账本：预期修订冲突、每玩家回执窗口退役与 v1/v2 编解码兼容性测试。

use mw_runtime::local::{Hook, LocalState, LocalWorld};
use mw_runtime::{
    BuildError, Builder, CommandError, MemoryStore, Module, ModuleSet, RawCmd, Stage, StateStore,
    System, Wake, WorldConfig, Writer,
};

const SYS: &str = "base:acc";

struct AccSys(u64);

impl Module for AccSys {
    fn id(&self) -> &'static str {
        SYS
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(AccSys(0))
    }
}

impl System for AccSys {
    type Snapshot = u64;
    fn name(&self) -> &'static str {
        SYS
    }
    fn tick(&mut self, _: &mut mw_runtime::Context<'_>) -> Wake {
        Wake::EveryTick
    }
    fn command(&mut self, _: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        let delta = u64::from_le_bytes(payload.try_into().map_err(|_| "负载无效")?);
        self.0 += delta;
        Ok(self.0.to_le_bytes().to_vec())
    }
    fn snapshot(&self) -> u64 {
        self.0
    }
    fn save(&self) -> Vec<u8> {
        self.0.to_le_bytes().to_vec()
    }
    fn restore(&self, _: u32, bytes: &[u8]) -> Result<Self, String> {
        Ok(Self(u64::from_le_bytes(
            bytes.try_into().map_err(|_| "存档无效")?,
        )))
    }
}

fn cmd(player: u64, op: u64, expected_revision: u64, delta: u64) -> RawCmd {
    RawCmd {
        player,
        op,
        expected_revision,
        target: SYS.into(),
        payload: delta.to_le_bytes().to_vec(),
    }
}

fn build_world() -> mw_runtime::World {
    let mut set = ModuleSet::new();
    set.add(AccSys(0));
    set.build(WorldConfig::default()).unwrap()
}

#[test]
fn expected_revision_mismatch_is_conflict_and_persists_in_v2() {
    let mut world = build_world();
    let first = world.submit(cmd(1, 10, 0, 7)).unwrap();
    assert_eq!(world.submit(cmd(1, 10, 0, 7)), Ok(first.clone()));
    assert_eq!(world.submit(cmd(1, 10, 1, 7)), Err(CommandError::Conflict));

    let mut store = MemoryStore::default();
    world.save(&mut store).unwrap();
    let mut loaded = build_world();
    loaded.load(&mut store).unwrap();
    assert_eq!(loaded.submit(cmd(1, 10, 0, 7)), Ok(first));
    assert_eq!(loaded.submit(cmd(1, 10, 1, 7)), Err(CommandError::Conflict));
}

#[test]
fn per_player_receipt_window_evicts_oldest_and_persists_retired_floor() {
    let mut world = build_world();
    let mut first_receipts = Vec::new();
    for i in 0..1024_u64 {
        first_receipts.push(world.submit(cmd(1, i, i, 1)).unwrap());
    }
    // 窗口未满前 op=0 仍命中回执。
    assert_eq!(world.submit(cmd(1, 0, 0, 1)), Ok(first_receipts[0].clone()));

    // 第 1025 条命令驱逐玩家 1 的 op=0。
    world.submit(cmd(1, 1024, 1024, 1)).unwrap();
    assert_eq!(
        world.submit(cmd(1, 0, 0, 1)),
        Err(CommandError::Rejected("操作编号已退役".into()))
    );
    assert_eq!(world.submit(cmd(1, 1, 1, 1)), Ok(first_receipts[1].clone()));

    // 不同玩家拥有独立窗口。
    assert!(world.submit(cmd(2, 0, 1025, 3)).is_ok());

    let mut store = MemoryStore::default();
    world.save(&mut store).unwrap();
    let mut loaded = build_world();
    loaded.load(&mut store).unwrap();
    assert_eq!(
        loaded.submit(cmd(1, 0, 0, 1)),
        Err(CommandError::Rejected("操作编号已退役".into()))
    );
    assert_eq!(
        loaded.submit(cmd(1, 1, 1, 1)),
        Ok(first_receipts[1].clone())
    );
    assert!(loaded.submit(cmd(2, 0, 1025, 3)).is_ok());
}

#[test]
fn local_world_rejects_retired_op_after_window_eviction() {
    struct BoxState(u64);
    impl LocalState for BoxState {
        type Frame<'a> = ();
        type View = u64;
        fn hooks() -> Vec<Hook<Self>> {
            vec![Hook(SYS, Stage::Sim, |_, _, _| false)]
        }
        fn command(&mut self, cmd: &RawCmd, _: u64) -> Result<Vec<u8>, String> {
            self.0 += u64::from(cmd.payload[0]);
            Ok(self.0.to_le_bytes().to_vec())
        }
        fn view(&self, _: u64) -> u64 {
            self.0
        }
        fn save_domains(&mut self, _: &mut dyn StateStore) -> Vec<String> {
            Vec::new()
        }
    }

    let mut local = LocalWorld::new(BoxState(0), 0).unwrap();
    for i in 0..=1024_u64 {
        local
            .submit(RawCmd {
                player: 9,
                op: i,
                expected_revision: i,
                target: SYS.into(),
                payload: vec![1],
            })
            .unwrap();
    }
    assert_eq!(
        local.submit(RawCmd {
            player: 9,
            op: 0,
            expected_revision: 0,
            target: SYS.into(),
            payload: vec![1],
        }),
        Err(CommandError::Rejected("操作编号已退役".into()))
    );
}

fn encode_legacy_v1_meta(now_ms: u64, rev: u64, op: u64, payload: &[u8], output: &[u8]) -> Vec<u8> {
    let mut w = Writer::new();
    w.u32(1).u64(now_ms).u64(0).u32(0); // meta v1, no registry tables
                                        // Legacy v1 CommandLog: entry count directly (no sentinel).
    w.u32(1)
        .u64(1)
        .u64(op)
        .str(SYS)
        .bytes(payload)
        .u64(rev)
        .bytes(output);
    // known_domains + nodes
    w.u32(1).str(SYS).u32(1).str(SYS).u64(rev).u8(1).u64(50);
    w.finish()
}

#[test]
fn legacy_v1_command_log_decodes_and_upgrades_to_v2() {
    let mut world = build_world();
    let payload = 9_u64.to_le_bytes();
    let output = 9_u64.to_le_bytes();
    world.submit(cmd(1, 5, 0, 9)).unwrap();
    let mut store = MemoryStore::default();
    world.save(&mut store).unwrap();

    let v1_meta = encode_legacy_v1_meta(0, 1, 5, &payload, &output);
    store.write_state("runtime-meta", &v1_meta).unwrap();

    let mut loaded = build_world();
    loaded.load(&mut store).unwrap();
    let expected = mw_runtime::Receipt {
        revision: 1,
        output: output.to_vec(),
    };
    // 旧格式未记录 expected_revision，因此仅比较目标与负载。
    assert_eq!(loaded.submit(cmd(1, 5, 0, 9)), Ok(expected.clone()));
    assert_eq!(loaded.submit(cmd(1, 5, 99, 9)), Ok(expected));
    assert_eq!(loaded.submit(cmd(1, 5, 0, 8)), Err(CommandError::Conflict));

    // 重新保存后升级为 v2 编码。
    loaded.save(&mut store).unwrap();
    let v2_bytes = store.read_state("runtime-meta").unwrap().unwrap();
    assert!(v2_bytes.len() > v1_meta.len());
    let mut reloaded = build_world();
    reloaded.load(&mut store).unwrap();
    assert_eq!(reloaded.submit(cmd(1, 5, 99, 9)).unwrap().revision, 1);
}

#[test]
fn corrupt_v2_command_log_is_rejected() {
    let mut store = MemoryStore::default();
    let mut w = Writer::new();
    w.u32(1).u64(0).u64(0).u32(0);
    w.u32(u32::MAX).u32(3); // 不支持的账本版本
    w.u32(0).u32(0);
    store.write_state("runtime-meta", &w.finish()).unwrap();
    let mut world = build_world();
    assert!(world.load(&mut store).is_err());

    let mut dup_retired = Writer::new();
    dup_retired.u32(1).u64(0).u64(0).u32(0);
    dup_retired
        .u32(u32::MAX)
        .u32(2)
        .u32(2)
        .u64(1)
        .u64(10)
        .u64(1)
        .u64(20)
        .u32(0);
    dup_retired.u32(0).u32(0);
    store
        .write_state("runtime-meta", &dup_retired.finish())
        .unwrap();
    assert!(world.load(&mut store).is_err());

    let mut bad_flag = Writer::new();
    bad_flag.u32(1).u64(0).u64(0).u32(0);
    bad_flag
        .u32(u32::MAX)
        .u32(2)
        .u32(0)
        .u32(1)
        .u64(1)
        .u64(1)
        .str(SYS)
        .bytes(&[])
        .u64(1)
        .bytes(&[])
        .u8(2)
        .u64(0);
    bad_flag.u32(0).u32(0);
    store
        .write_state("runtime-meta", &bad_flag.finish())
        .unwrap();
    assert!(world.load(&mut store).is_err());
}
