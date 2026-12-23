//! 谐质管网与泵的契约。期望值手算：泵与每段管每整秒至多 20 谐。

use mw_mod_magic::{Dir, EssenceNet, EssenceStoreModule, NetView, STORE_ID};
use mw_runtime::{coord, Coord};
use mw_runtime::{BlockPos, ModuleSet, RawCmd, System, World, WorldConfig};

struct Rig {
    w: World,
    op: u64,
}

impl Rig {
    fn new() -> Self {
        let mut set = ModuleSet::new();
        set.add(EssenceStoreModule);
        Self {
            w: set.build(WorldConfig::default()).expect("装配"),
            op: 0,
        }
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
    fn run(&mut self, ms: u64) {
        self.w.advance(ms).unwrap();
    }
    fn view(&self) -> NetView {
        self.w.snapshot::<NetView>().unwrap().1.clone()
    }
    fn tank(&self, x: i32, z: i32) -> u32 {
        self.view().tanks[&BlockPos::new(coord(x), 0, coord(z))]
            .held
            .values()
            .sum()
    }
    /// 一条直线：源罐(0)、泵(1)、管(2..=4)、目标罐(5)。
    fn line(&mut self) {
        self.ok("place 0 0 0 tank_dense");
        self.ok("place 1 0 0 pump");
        for x in 2..5 {
            self.ok(&format!("place {x} 0 0 pipe"));
        }
        self.ok("place 5 0 0 tank_reinforced");
        self.ok("fill 0 0 0 rigid 500");
    }
}

#[test]
fn pump_pushes_twenty_per_second_through_pipes() {
    let mut r = Rig::new();
    r.line();
    r.run(1000);
    assert_eq!((r.tank(0, 0), r.tank(5, 0)), (480, 20));
    r.run(60_000);
    // 目标罐 256 满了就停。
    assert_eq!((r.tank(0, 0), r.tank(5, 0)), (244, 256));
}

#[test]
fn two_pumps_share_a_segment_limit() {
    let mut r = Rig::new();
    r.line();
    r.ok("place 2 0 -2 tank");
    r.ok("place 2 0 -1 pump");
    r.ok("set 2 0 -1 dir +z");
    r.ok("fill 2 0 -2 rigid 64");
    r.run(1000);
    // 两台泵都要走 (2,0,0) 这段，一秒合计只过 20。
    assert_eq!(r.tank(5, 0), 20);
}

#[test]
fn filter_blocks_and_direction_matters() {
    let mut r = Rig::new();
    r.line();
    r.ok("set 3 0 0 allow flow");
    r.run(5000);
    assert_eq!(r.tank(5, 0), 0, "过滤器只放行流");
    r.ok("set 3 0 0 allow");
    r.ok("set 1 0 0 dir -x");
    r.run(5000);
    assert_eq!(r.tank(5, 0), 0, "朝向反了，背后没有源罐");
    r.ok("set 1 0 0 dir +x");
    r.run(1000);
    assert_eq!(r.tank(5, 0), 20);
}

#[test]
fn pipes_and_pumps_survive_save_and_restore() {
    let mut sys = EssenceNet::default();
    sys.command(0, b"place 1 0 0 pump").unwrap();
    sys.command(0, b"set 1 0 0 dir +y").unwrap();
    sys.command(0, b"place 2 0 0 pipe").unwrap();
    sys.command(0, b"set 2 0 0 allow rigid").unwrap();
    let back = EssenceNet::default().restore(1, &sys.save()).unwrap();
    assert_eq!(back.view(), sys.view());
    assert_eq!(back.view().pumps[&BlockPos::new(1, 0, 0)], Dir::Up);
}

#[test]
fn pipe_line_at_the_end_of_the_coordinate_range_runs_and_reloads() {
    // 同一条直线整体平移到坐标类型的上端，结果与原点处一致。
    let base = Coord::MAX - 5;
    let mut r = Rig::new();
    let at = |x: Coord| format!("{} 0 {}", base + x, Coord::MIN);
    r.ok(&format!("place {} tank_dense", at(0)));
    r.ok(&format!("place {} pump", at(1)));
    for x in 2..5 {
        r.ok(&format!("place {} pipe", at(x)));
    }
    r.ok(&format!("place {} tank_reinforced", at(5)));
    r.ok(&format!("fill {} rigid 500", at(0)));
    r.run(1000);
    let pos = BlockPos::new(base + 5, 0, Coord::MIN);
    assert_eq!(r.view().tanks[&pos].held.values().sum::<u32>(), 20);
    let mut sys = EssenceNet::default();
    sys.command(0, format!("place {} pipe", at(2)).as_bytes())
        .unwrap();
    let back = EssenceNet::default().restore(1, &sys.save()).unwrap();
    assert_eq!(back.view(), sys.view());
}
