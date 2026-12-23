//! 谐罐与端口接罐的契约。期望值手算：谐罐 64 / 256 / 1,024，端口每整秒至多 20 谐。

use mw_mod_magic::{EssenceStoreModule, NetView, TankKind, STORE_ID};
use mw_runtime::coord;
use mw_runtime::{BlockPos, ModuleSet, RawCmd, World, WorldConfig};

struct Rig {
    w: World,
    op: u64,
}

impl Rig {
    fn new() -> Self {
        let mut set = ModuleSet::new();
        set.add(EssenceStoreModule);
        let mut r = Self {
            w: set.build(WorldConfig::default()).expect("装配"),
            op: 0,
        };
        r.ok("place 0 0 0 terminal 2");
        r
    }
    fn send(&mut self, text: &str) -> Result<Vec<u8>, String> {
        self.op += 1;
        let rev = self.w.revision(STORE_ID).unwrap();
        self.w
            .submit(RawCmd {
                player: 1,
                op: self.op,
                expected_revision: rev,
                target: STORE_ID.into(),
                payload: text.as_bytes().to_vec(),
            })
            .map(|r| r.output)
            .map_err(|e| format!("{e:?}"))
    }
    fn ok(&mut self, text: &str) {
        self.send(text).unwrap();
    }
    fn n(&mut self, text: &str) -> u32 {
        u32::from_le_bytes(self.send(text).unwrap().try_into().unwrap())
    }
    fn run(&mut self, ms: u64) {
        self.w.advance(ms).unwrap();
    }
    fn view(&self) -> NetView {
        self.w.snapshot::<NetView>().unwrap().1.clone()
    }
    /// 放在 (x,0,1) 的谐罐存量。
    fn tank(&self, x: i32) -> u32 {
        self.view().tanks[&BlockPos::new(coord(x), 0, 1)]
            .held
            .values()
            .sum()
    }
    fn stock(&self) -> u32 {
        self.view().terminals[&BlockPos::new(0, 0, 0)]
            .stock
            .values()
            .sum()
    }
    /// 在 (x,0,0) 放端口，贴着它在 (x,0,1) 放罐并接上。
    fn pair(&mut self, x: i32, port: &str, tank: &str) {
        self.ok(&format!("place {x} 0 0 {port}"));
        self.ok(&format!("place {x} 0 1 {tank}"));
        self.ok(&format!("link {x} 0 0 0 0 0"));
        self.ok(&format!("set {x} 0 0 tank {x} 0 1"));
    }
}

#[test]
fn tank_holds_one_kind_up_to_its_capacity() {
    let mut r = Rig::new();
    r.ok("place 5 0 0 tank");
    r.ok("place 6 0 0 tank_dense");
    assert_eq!(r.n("fill 5 0 0 rigid 100"), 64);
    assert!(r.send("fill 5 0 0 flow 1").unwrap_err().contains("另一种"));
    assert_eq!(r.n("fill 6 0 0 rigid 2000"), 1024);
    assert_eq!(r.n("drain 5 0 0 rigid 80"), 64);
    // 抽空后可以换种类。
    assert_eq!(r.n("fill 5 0 0 flow 1"), 1);
    assert_eq!(
        r.view().tanks[&BlockPos::new(6, 0, 0)].kind,
        TankKind::Dense
    );
    assert_eq!(
        String::from_utf8(r.send("dismantle 5 0 0").unwrap()).unwrap(),
        "buffer:flow=1"
    );
}

#[test]
fn converter_and_import_port_draw_from_the_adjacent_tank() {
    let mut r = Rig::new();
    r.pair(1, "converter", "tank");
    r.n("fill 1 0 1 rigid 40");
    r.run(1000);
    assert_eq!((r.tank(1), r.stock()), (0, 40));
    r.pair(2, "import", "tank_reinforced");
    r.ok("set 2 0 0 allow flow");
    r.ok("set 2 0 0 keep flow 10");
    r.n("fill 2 0 1 flow 100");
    r.run(1000);
    assert_eq!((r.tank(2), r.stock()), (80, 60));
    r.run(10_000);
    // 100 减保留 10，共抽走 90。
    assert_eq!((r.tank(2), r.stock()), (10, 130));
}

#[test]
fn export_and_converter_out_fill_the_tank_without_mixing() {
    let mut r = Rig::new();
    r.n("insert 0 0 0 heat 500");
    r.n("insert 0 0 0 ash 500");
    r.pair(1, "export", "tank");
    r.ok("set 1 0 0 target heat 100");
    r.ok("set 1 0 0 target ash 100");
    r.run(10_000);
    // 目标 100 超过罐容量 64；罐里先进了 heat，ash 不混装。
    assert_eq!(r.tank(1), 64);
    assert_eq!(r.view().tanks[&BlockPos::new(1, 0, 1)].held.len(), 1);
    r.pair(2, "converter", "tank_reinforced");
    r.n("fill 2 0 1 rigid 1");
    r.ok("set 2 0 0 mode out heat");
    r.run(3000);
    assert_eq!(r.tank(2), 1, "罐里是另一种谐质，不放出");
}

#[test]
fn attach_needs_an_adjacent_tank_and_removal_detaches() {
    let mut r = Rig::new();
    r.ok("place 1 0 0 import");
    r.ok("place 3 0 0 tank");
    assert!(r.send("set 1 0 0 tank 3 0 0").unwrap_err().contains("贴着"));
    assert!(r
        .send("set 1 0 0 tank 9 9 9")
        .unwrap_err()
        .contains("没有谐罐"));
    r.ok("place 2 0 0 supply");
    assert!(r
        .send("set 2 0 0 tank 3 0 0")
        .unwrap_err()
        .contains("供给口"));
    r.ok("place 0 1 0 tank");
    r.ok("place 0 2 0 import");
    r.ok("set 0 2 0 tank 0 1 0");
    r.ok("dismantle 0 1 0");
    // 罐拆了端口自动脱开，再脱一次也合法。
    r.ok("set 0 2 0 tank none");
}
