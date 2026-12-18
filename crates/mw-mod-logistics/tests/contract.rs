//! 物流接线模块（mw-mod-logistics）守恒、确定性、存档往返与停用契约测试。

use mw_mod_logistics::{LogisticsModule, LogisticsSnapshot, LogisticsSystem, LOGISTICS_ID};
use mw_runtime::{
    BuildError, Builder, Context, Module, ModuleSet, RawCmd, System, Wake, WorldConfig,
};

fn cfg(threads: usize) -> WorldConfig {
    WorldConfig {
        seed: 17,
        tick_ms: 50,
        threads,
    }
}

fn cmd(op: u64, rev: u64, payload: &str) -> RawCmd {
    RawCmd {
        target: LOGISTICS_ID.into(),
        player: 1,
        op,
        expected_revision: rev,
        payload: payload.as_bytes().to_vec(),
    }
}

fn snap(w: &mw_runtime::World) -> (u64, LogisticsSnapshot) {
    let (r, s) = w.snapshot::<LogisticsSnapshot>().unwrap();
    (r, s.clone())
}

struct PeerSystem;
impl System for PeerSystem {
    type Snapshot = u64;
    fn name(&self) -> &'static str {
        "base:peer"
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        ctx.changed();
        Wake::EveryTick
    }
    fn snapshot(&self) -> u64 {
        7
    }
    fn save(&self) -> Vec<u8> {
        vec![]
    }
    fn restore(&self, _: u32, _: &[u8]) -> Result<Self, String> {
        Ok(Self)
    }
}
impl Module for PeerSystem {
    fn id(&self) -> &'static str {
        "base:peer"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(Self)
    }
}

#[test]
fn conservation_tags_idempotency_and_disable() {
    let mut set = ModuleSet::new();
    set.add(LogisticsModule);
    let mut w = set.build(cfg(1)).unwrap();

    let mut r = w
        .submit(cmd(1, 0, "chest_add 0 0 0 8 64"))
        .unwrap()
        .revision;
    r = w
        .submit(cmd(2, r, "chest_add 3 0 0 8 64"))
        .unwrap()
        .revision;
    r = w
        .submit(cmd(3, r, "chest_put 0 0 0 1 24"))
        .unwrap()
        .revision;
    assert!(w.submit(cmd(4, r, "link_item 0 0 0 0 0 0 2 1")).is_err());
    r = w
        .submit(cmd(5, r, "link_item 0 0 0 3 0 0 3 1"))
        .unwrap()
        .revision;
    r = w
        .submit(cmd(6, r, "tank_add 0 1 0 10000"))
        .unwrap()
        .revision;
    r = w
        .submit(cmd(7, r, "tank_add 2 1 0 10000"))
        .unwrap()
        .revision;
    r = w
        .submit(cmd(8, r, "tank_fill 0 1 0 2 5000"))
        .unwrap()
        .revision;
    r = w
        .submit(cmd(9, r, "link_fluid 0 1 0 2 1 0 2 1"))
        .unwrap()
        .revision;

    let first = w.submit(cmd(10, r, "tag_set 1 0 0 3")).unwrap();
    assert_eq!(first, w.submit(cmd(10, r, "tag_set 1 0 0 3")).unwrap());
    assert!(w
        .submit(cmd(11, first.revision, "tag_set 1 0 0 0"))
        .is_err());

    // 中途推进检查物品与液体完全守恒，随后跑到全部送达终点。
    w.advance(2_000).unwrap();
    let (_, mid) = snap(&w);
    assert_eq!(mid.items_stored + mid.items_in_transit, 24);
    assert_eq!(mid.fluid_stored_ml + mid.fluid_in_transit_ml, 5_000);
    assert!(mid.items_in_transit > 0 && mid.fluid_in_transit_ml > 0);
    assert_eq!(mid.tag_count, 1);

    w.advance(15_000).unwrap();
    let (_, done) = snap(&w);
    assert_eq!((done.items_stored, done.items_in_transit), (24, 0));
    assert_eq!((done.fluid_stored_ml, done.fluid_in_transit_ml), (5_000, 0));
    assert_eq!(done.chests[1].total, 24);
    assert_eq!(done.tanks[1].contents, Some((2, 5_000)));

    let mut trimmed = ModuleSet::new();
    trimmed
        .add(LogisticsModule)
        .add(PeerSystem)
        .disable(LOGISTICS_ID);
    let mut dw = trimmed.build(cfg(1)).unwrap();
    dw.advance(200).unwrap();
    assert_eq!(dw.snapshot::<u64>().unwrap().1, &7);
    assert!(dw.snapshot::<LogisticsSnapshot>().is_none());
}

#[test]
fn determinism_and_mid_transit_save_restore_roundtrip() {
    let run = |threads: usize, segmented: bool| {
        let mut set = ModuleSet::new();
        set.add(LogisticsModule);
        let mut w = set.build(cfg(threads)).unwrap();
        let mut r = w
            .submit(cmd(1, 0, "chest_add 0 0 0 4 64"))
            .unwrap()
            .revision;
        r = w
            .submit(cmd(2, r, "chest_add 4 0 0 4 64"))
            .unwrap()
            .revision;
        r = w
            .submit(cmd(3, r, "chest_put 0 0 0 1 16"))
            .unwrap()
            .revision;
        r = w
            .submit(cmd(4, r, "link_item 0 0 0 4 0 0 4 0"))
            .unwrap()
            .revision;
        r = w.submit(cmd(5, r, "tank_add 0 2 0 8000")).unwrap().revision;
        r = w.submit(cmd(6, r, "tank_add 4 2 0 8000")).unwrap().revision;
        r = w
            .submit(cmd(7, r, "tank_fill 0 2 0 1 4000"))
            .unwrap()
            .revision;
        w.submit(cmd(8, r, "link_fluid 0 2 0 4 2 0 3 0")).unwrap();
        if segmented {
            for _ in 0..40 {
                w.step().unwrap();
            }
        } else {
            w.advance(2_000).unwrap();
        }
        (w.digest(), snap(&w).1)
    };
    let (d1, s1) = run(1, false);
    for th in [2, 4, 8] {
        let (dt, st) = run(th, true);
        assert_eq!((dt, st), (d1, s1.clone()));
    }
    assert!(s1.items_in_transit > 0);

    let mut sys = LogisticsSystem::empty();
    sys.command(0, b"chest_add 0 0 0 4 64").unwrap();
    sys.command(0, b"chest_add 2 0 0 4 64").unwrap();
    sys.command(0, b"chest_put 0 0 0 1 12").unwrap();
    sys.command(0, b"link_item 0 0 0 2 0 0 3 1").unwrap();
    sys.command(0, b"tag_set 1 0 0 5").unwrap();
    let saved = sys.save();
    let restored = sys.restore(1, &saved).unwrap();
    assert_eq!(restored.save(), saved);
    assert!(sys.restore(2, &saved).is_err());
    assert!(sys.restore(1, &[1, 2, 3]).is_err());
}
