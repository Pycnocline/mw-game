//! 自动谐工作台的契约。期望值手算。

use mw_mod_magic::{BenchStage, BenchView, EssenceNet};
use mw_runtime::{BlockPos, System};

struct Rig {
    w: mw_runtime::World,
    op: u64,
}

impl Rig {
    fn new() -> Self {
        let mut set = mw_runtime::ModuleSet::new();
        set.add(mw_mod_magic::EssenceStoreModule);
        let mut r = Self {
            w: set.build(mw_runtime::WorldConfig::default()).expect("装配"),
            op: 0,
        };
        r.ok("place 0 0 0 terminal 2");
        r.ok("place 1 0 0 bench");
        r.ok("link 1 0 0 0 0 0");
        r
    }
    fn send(&mut self, text: &str) -> Result<Vec<u8>, String> {
        self.op += 1;
        let id = mw_mod_magic::STORE_ID;
        let rev = self.w.revision(id).unwrap();
        self.w
            .submit(mw_runtime::RawCmd {
                player: 1,
                op: self.op,
                expected_revision: rev,
                target: id.into(),
                payload: text.as_bytes().to_vec(),
            })
            .map(|r| r.output)
            .map_err(|e| format!("{e:?}"))
    }
    fn ok(&mut self, text: &str) {
        self.send(text).unwrap();
    }
    fn bench(&self) -> BenchView {
        let view = self.w.snapshot::<mw_mod_magic::NetView>().unwrap().1;
        view.benches[&BlockPos::new(1, 0, 0)].clone()
    }
}

#[test]
fn bench_pauses_with_shortfall_then_orders_and_counts_completion() {
    let mut r = Rig::new();
    r.ok("set 1 0 0 pattern scrap_ore rigid 3");
    r.ok("set 1 0 0 scrap scrap_ore 100");
    r.ok("set 1 0 0 need rigid 10");
    r.ok("set 1 0 0 batch 1");
    r.w.advance(1000).unwrap();
    let v = r.bench();
    assert!(matches!(v.stage, BenchStage::Paused(_)));
    // 缺 10 谐，每件析 3，向上取整 4 件。
    assert_eq!(v.extract, vec![("scrap_ore".to_owned(), 4)]);
    r.ok("insert 0 0 0 rigid 12");
    r.w.advance(1000).unwrap();
    assert_eq!(r.bench().stage, BenchStage::Ready);
    assert!(r.send("set 1 0 0 batch 2").unwrap_err().contains("在办"));
    r.ok("place 2 0 0 supply");
    r.ok("link 2 0 0 0 0 0");
    r.ok("set 2 0 0 batch 1");
    r.w.advance(3000).unwrap();
    let v = r.bench();
    assert_eq!((v.stage, v.done), (BenchStage::Idle, 1));
}

#[test]
fn bench_needs_a_pattern_and_survives_restore() {
    let mut sys = EssenceNet::default();
    sys.command(0, b"place 1 0 0 bench").unwrap();
    assert!(sys.command(0, b"set 1 0 0 batch 1").is_err());
    sys.command(0, b"set 1 0 0 need rigid 5 flow 2").unwrap();
    sys.command(0, b"set 1 0 0 pattern bone rigid 1").unwrap();
    sys.command(0, b"set 1 0 0 scrap bone 7").unwrap();
    sys.command(0, b"set 1 0 0 batch 9").unwrap();
    let back = EssenceNet::default().restore(1, &sys.save()).unwrap();
    assert_eq!(back.view(), sys.view());
    assert_eq!(back.save(), sys.save());
}

#[test]
fn recipe_bench_waits_for_items_and_rejects_replies() {
    let mut r = Rig::new();
    r.ok("insert 0 0 0 rigid 50");
    r.ok("set 1 0 0 need rigid 10");
    r.ok("set 1 0 0 chest 1 1 0");
    r.ok("set 1 0 0 recipe coal 1 copper_ore 2");
    r.ok("place 1 0 1 supply");
    r.ok("link 1 0 1 0 0 0");
    r.ok("set 1 0 1 bench 1 0 0");
    r.ok("set 1 0 0 batch 4");
    assert!(r.send("crafted 1 0 0 4").is_err(), "料还没到，不认答复");
    r.w.advance(3000).unwrap();
    assert_eq!(r.bench().stage, BenchStage::Craft);
    assert!(r.send("crafted 1 0 0 3").is_err());
    r.ok("crafted 1 0 0 4");
    assert!(r.send("crafted 1 0 0 4").is_err(), "重复答复");
    assert_eq!((r.bench().stage, r.bench().done), (BenchStage::Idle, 1));
}
