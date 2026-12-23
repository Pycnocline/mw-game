//! 相同的旧版操作记录在迁移前后必须给出相同的掉落物及存档字节。
use mw_drops::{Drops, Field};
use mw_mod_drops::{DropsModule, DropsSnapshot, DropsSystem, DROPS_ID};
use mw_runtime::Coord;
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, WorldConfig};

struct Ground;
impl Field for Ground {
    fn solid(&self, c: [Coord; 3]) -> bool {
        c[1] < 0
    }
    fn wet(&self, _: [Coord; 3]) -> bool {
        false
    }
    fn flow(&self, _: [Coord; 3]) -> [f32; 2] {
        [0.; 2]
    }
}

#[test]
fn same_desktop_inputs_preserve_exact_legacy_bytes() {
    let mut old = Drops::new();
    let mut now = DropsSystem::empty();
    old.spawn([1., 1.8, 3.4], [0., 1.5, 5.], 0, 4, 1.6);
    now.throw([1., 2., 3.], [0., 0., 1.], 0, 4);
    old.scatter([1.5, 2.5, 3.5], 1, 130, 64, 0.4);
    now.broken([1, 2, 3], 1, 130, 64);
    for _ in 0..100 {
        old.tick(0.02, &Ground, &|_| 64);
        now.step(0.02, &Ground, &|_| 64);
    }
    let pos = old.iter().next().unwrap().pos;
    let mut accept = |_: u32, n: u32| n.saturating_sub(2);
    assert_eq!(
        old.collect(pos, 0.02, &mut accept),
        now.collect(pos, 0.02, &mut accept)
    );
    assert_eq!(old.to_bytes(), now.legacy_bytes());
    let mut copy = DropsSystem::default();
    copy.load_legacy(&old.to_bytes()).unwrap();
    let mut broken = old.to_bytes();
    broken[16..20].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(copy.load_legacy(&broken).is_err());
    assert_eq!(old.to_bytes(), copy.legacy_bytes());
}

#[test]
fn saving_with_module_off_preserves_scatter_and_idempotency() {
    let mut set = ModuleSet::new();
    set.add(DropsModule);
    let mut w = set.build(WorldConfig::default()).unwrap();
    let cmd = RawCmd {
        target: DROPS_ID.into(),
        player: 1,
        op: 1,
        expected_revision: 0,
        payload: b"scatter 0 4000 0 1 512 400".to_vec(),
    };
    let receipt = w.submit(cmd.clone()).unwrap();
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut off = set.disable(DROPS_ID).build(WorldConfig::default()).unwrap();
    off.load(&mut store).unwrap();
    off.save(&mut store).unwrap();
    off.step().unwrap();
    assert!(off.snapshot::<DropsSnapshot>().is_none());
    let before = w.digest();
    w.load(&mut store).unwrap();
    assert_eq!(w.submit(cmd).unwrap(), receipt);
    assert_eq!(w.digest(), before);
}
