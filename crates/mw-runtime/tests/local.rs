//! 临时借入的帧状态和持久设备状态有不同生命周期。
use mw_runtime::local::{Hook, LocalState, LocalWorld};
use mw_runtime::{CommandError, MemoryStore, RawCmd, Stage, StateStore};
use std::time::Duration;

#[derive(Default)]
struct Workshop(u64);
const MACHINE: &str = "base:machine";
const POWER: &str = "base:power";

impl LocalState for Workshop {
    type Frame<'a> = &'a mut Vec<&'static str>;
    type View = (u64, u64);
    fn hooks() -> Vec<Hook<Self>> {
        vec![
            Hook(MACHINE, Stage::Sim, |state, log, dt| {
                state.0 += dt.to - dt.from;
                log.push(MACHINE);
                dt.from != dt.to
            }),
            Hook(POWER, Stage::PreSim, |_, log, _| {
                log.push(POWER);
                false
            }),
        ]
    }
    fn command(&mut self, cmd: &RawCmd, _: u64) -> Result<Vec<u8>, String> {
        let [n] = cmd.payload.as_slice() else {
            return Err("数量格式错误".into());
        };
        self.0 += u64::from(*n);
        Ok(self.0.to_le_bytes().to_vec())
    }
    fn view(&self, now: u64) -> Self::View {
        (now, self.0)
    }
    fn save_domains(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        store.write_state("stock", &self.0.to_le_bytes()).unwrap();
        Vec::new()
    }
    fn align(&mut self, _: u64, store: &mut dyn StateStore) -> Result<(), String> {
        let bytes = store.read_state("stock").unwrap().ok_or("缺失库存")?;
        self.0 = u64::from_le_bytes(bytes.try_into().map_err(|_| "损坏的库存")?);
        Ok(())
    }
}

fn order(op: u64) -> RawCmd {
    RawCmd {
        player: 2,
        op,
        expected_revision: 0,
        target: MACHINE.into(),
        payload: vec![5],
    }
}

#[test]
fn one_receipt_while_offline_then_resume_without_double_credit() {
    let mut world = LocalWorld::new(Workshop::default(), 0).unwrap();
    let mut store = MemoryStore::default();
    let mut log = Vec::new();
    let receipt = world.submit(order(1)).unwrap();
    world.advance(Duration::from_micros(1500), &mut &mut log);
    assert_eq!(log, [POWER, MACHINE]);
    assert_eq!(world.snapshot(), (1, 6));
    assert!(world.save(&mut store).is_empty());

    let mut paused = LocalWorld::new(Workshop::default(), 0).unwrap();
    paused.disable(MACHINE).unwrap();
    paused.restore_clock(&mut store).unwrap();
    assert_eq!(paused.submit(order(1)), Ok(receipt));
    assert_eq!(
        paused.submit(order(2)),
        Err(CommandError::UnknownTarget(MACHINE.into()))
    );
    assert!(paused.edit(MACHINE).is_none());
    let mut log = Vec::new();
    paused.advance(Duration::from_micros(7500), &mut &mut log);
    assert_eq!(log, [POWER]);
    assert_eq!(paused.snapshot(), (9, 6));
    assert!(paused.save(&mut store).is_empty());

    let mut resumed = LocalWorld::new(Workshop::default(), 0).unwrap();
    resumed.restore_clock(&mut store).unwrap();
    resumed.advance(Duration::from_millis(3), &mut &mut log);
    assert_eq!(resumed.snapshot(), (12, 9));
    assert_eq!(resumed.revision(MACHINE), Some(3));
    assert_eq!(resumed.revision(POWER), Some(0));
}

#[test]
fn bad_metadata_does_not_replace_the_current_world() {
    let mut world = LocalWorld::new(Workshop(41), 3).unwrap();
    let mut store = MemoryStore::default();
    world.save(&mut store);
    let mut raw = store.read_state("runtime_local").unwrap().unwrap();
    raw.push(1);
    store.write_state("runtime_local", &raw).unwrap();
    let mut fresh = LocalWorld::new(Workshop(23), 0).unwrap();
    assert!(fresh.restore_clock(&mut store).is_err());
    assert_eq!(fresh.snapshot(), (0, 23));
}
