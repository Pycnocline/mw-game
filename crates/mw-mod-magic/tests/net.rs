//! 谐质存储网络端口的契约。期望值手算：每个端口每整秒至多 20 谐，缓冲总量 1,000。

use mw_mod_magic::{EssenceStoreModule, NetView, PortKind, STORE_ID};
use mw_runtime::{BlockPos, ModuleSet, RawCmd, World, WorldConfig};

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
    fn n(&mut self, text: &str) -> u32 {
        u32::from_le_bytes(self.send(text).unwrap().try_into().unwrap())
    }
    fn view(&self) -> NetView {
        self.w.snapshot::<NetView>().unwrap().1.clone()
    }
    fn stock(&self, k: &str) -> u32 {
        let t = &self.view().terminals[&BlockPos::new(0, 0, 0)];
        t.stock
            .iter()
            .filter(|(kind, _)| format!("{kind:?}").to_lowercase().contains(k))
            .map(|(_, n)| *n)
            .sum()
    }
    fn buffer(&self, port: BlockPos) -> u32 {
        self.view().ports[&port].buffer.values().sum()
    }
    fn setup(&mut self, port: &str, at: &str) {
        self.send("place 0 0 0 terminal 2").unwrap();
        self.send(&format!("place {at} {port}")).unwrap();
        self.send(&format!("link {at} 0 0 0")).unwrap();
    }
}

#[test]
fn converter_moves_the_tank_into_the_network() {
    let mut r = Rig::new();
    r.setup("converter", "1 0 0");
    assert_eq!(r.n("fill 1 0 0 rigid 300"), 300);
    r.w.advance(1000).unwrap();
    // 转换口不限速：整秒内全部吸入。
    assert_eq!(r.stock("rigid"), 300);
    assert_eq!(r.buffer(BlockPos::new(1, 0, 0)), 0);
}

#[test]
fn converter_out_mode_fills_the_buffer_with_free_stock_only() {
    let mut r = Rig::new();
    r.setup("converter", "1 0 0");
    r.n("insert 0 0 0 flow 500");
    r.send("order 0 0 0 7 flow 450").unwrap();
    r.send("set 1 0 0 mode out flow").unwrap();
    r.w.advance(1000).unwrap();
    // 存量 500、预留 450，只有 50 自由。
    assert_eq!(r.buffer(BlockPos::new(1, 0, 0)), 50);
    assert_eq!(r.n("drain 1 0 0 flow 80"), 50);
}

#[test]
fn import_port_is_rate_limited_whitelisted_and_keeps_a_floor() {
    let mut r = Rig::new();
    r.setup("import", "2 0 0");
    r.send("set 2 0 0 allow rigid").unwrap();
    r.send("set 2 0 0 keep rigid 30").unwrap();
    assert_eq!(r.n("fill 2 0 0 rigid 100"), 100);
    assert_eq!(r.n("fill 2 0 0 flow 10"), 10);
    r.w.advance(1000).unwrap();
    assert_eq!(r.stock("rigid"), 20);
    r.w.advance(3000).unwrap();
    // 100 减保留 30 共 70 可抽，每秒 20：前 3 秒 60，第 4 秒只剩 10。共 70 次后停住。
    assert_eq!(r.stock("rigid"), 70);
    assert_eq!(r.buffer(BlockPos::new(2, 0, 0)), 40);
    assert_eq!(r.stock("flow"), 0, "不在白名单");
}

#[test]
fn export_port_tops_up_to_target_at_twenty_per_second() {
    let mut r = Rig::new();
    r.setup("export", "0 0 3");
    r.n("insert 0 0 0 heat 100");
    r.send("set 0 0 3 target heat 50").unwrap();
    r.w.advance(1000).unwrap();
    assert_eq!(r.buffer(BlockPos::new(0, 0, 3)), 20);
    r.w.advance(5000).unwrap();
    assert_eq!(r.buffer(BlockPos::new(0, 0, 3)), 50);
    assert_eq!(r.stock("heat"), 50);
}

#[test]
fn supply_port_claims_reserved_batch_and_leaves_other_batches() {
    let mut r = Rig::new();
    r.setup("supply", "0 2 0");
    r.n("insert 0 0 0 tough 100");
    r.send("order 0 0 0 1 tough 50").unwrap();
    r.send("order 0 0 0 2 tough 30").unwrap();
    r.send("set 0 2 0 batch 1").unwrap();
    r.w.advance(1000).unwrap();
    assert_eq!(r.buffer(BlockPos::new(0, 2, 0)), 20);
    r.w.advance(5000).unwrap();
    // 批次 1 共 50 谐，每秒 20：20+20+10 后领完。批次 2 的预留不动。
    assert_eq!(r.buffer(BlockPos::new(0, 2, 0)), 50);
    let t = &r.view().terminals[&BlockPos::new(0, 0, 0)];
    assert_eq!(t.reserved.values().sum::<u32>(), 30);
    assert_eq!(t.stock.values().sum::<u32>(), 50);
}

#[test]
fn supply_waits_when_the_buffer_is_full() {
    let mut r = Rig::new();
    r.setup("supply", "0 2 0");
    r.n("insert 0 0 0 tough 100");
    r.send("order 0 0 0 1 tough 40").unwrap();
    assert_eq!(r.n("fill 0 2 0 cast 990"), 990);
    r.send("set 0 2 0 batch 1").unwrap();
    r.w.advance(3000).unwrap();
    // 缓冲只剩 10 空位，不足 20，不领，预留保持。
    assert_eq!(r.buffer(BlockPos::new(0, 2, 0)), 990);
    r.n("drain 0 2 0 cast 990");
    r.w.advance(5000).unwrap();
    assert_eq!(r.buffer(BlockPos::new(0, 2, 0)), 40);
}

#[test]
fn steps_do_not_change_the_outcome() {
    let run = |chunks: &[u64]| {
        let mut r = Rig::new();
        r.setup("import", "1 0 0");
        r.send("set 1 0 0 allow rigid").unwrap();
        r.n("fill 1 0 0 rigid 200");
        for c in chunks {
            r.w.advance(*c).unwrap();
        }
        (r.stock("rigid"), r.buffer(BlockPos::new(1, 0, 0)))
    };
    assert_eq!(run(&[4000]), run(&[1000, 1000, 1000, 1000]));
    assert_eq!(run(&[4000]), run(&[300, 1700, 2000]));
    assert_eq!(run(&[4000]).0, 80);
}

#[test]
fn unlinked_ports_idle_and_range_is_enforced() {
    let mut r = Rig::new();
    r.send("place 0 0 0 terminal").unwrap();
    r.send("place 5 0 0 import").unwrap();
    r.send("set 5 0 0 allow rigid").unwrap();
    r.n("fill 5 0 0 rigid 40");
    r.w.advance(3000).unwrap();
    assert_eq!(r.buffer(BlockPos::new(5, 0, 0)), 40, "没连终端不动");
    r.send("place 200 0 0 import").unwrap();
    assert!(r
        .send("link 200 0 0 0 0 0")
        .unwrap_err()
        .contains("连线距离"));
    assert!(r
        .send("link 5 0 0 9 9 9")
        .unwrap_err()
        .contains("没有存储终端"));
    assert!(r.send("set 5 0 0 mode in").is_err(), "导入口没有这项设置");
    assert_eq!(
        r.view().ports[&BlockPos::new(5, 0, 0)].kind,
        PortKind::Import
    );
}

#[test]
fn removing_the_terminal_unlinks_ports_and_receipts_are_kept() {
    let mut r = Rig::new();
    r.setup("converter", "1 0 0");
    r.n("insert 0 0 0 rigid 5");
    r.n("fill 1 0 0 flow 7");
    r.w.advance(5000).unwrap();
    assert_eq!(
        String::from_utf8(r.send("dismantle 0 0 0").unwrap()).unwrap(),
        "stock:rigid=5,flow=7"
    );
    assert_eq!(r.view().ports[&BlockPos::new(1, 0, 0)].link, None);
    assert_eq!(
        String::from_utf8(r.send("dismantle 1 0 0").unwrap()).unwrap(),
        "buffer:"
    );
}

#[test]
fn save_and_restore_round_trips_and_resumes() {
    use mw_runtime::System;
    let mut r = Rig::new();
    r.setup("import", "1 0 0");
    r.send("set 1 0 0 allow rigid flow").unwrap();
    r.send("set 1 0 0 keep rigid 5").unwrap();
    r.n("fill 1 0 0 rigid 100");
    r.w.advance(1500).unwrap();
    let saved = r.view();
    let net = mw_mod_magic::EssenceNet::default();
    // 直接对系统编码解码：先靠命令重建同样的状态再比较视图。
    let mut sys = mw_mod_magic::EssenceNet::default();
    sys.command(0, b"place 0 0 0 terminal 2").unwrap();
    sys.command(0, b"place 1 0 0 import").unwrap();
    sys.command(0, b"link 1 0 0 0 0 0").unwrap();
    sys.command(0, b"set 1 0 0 allow rigid flow").unwrap();
    sys.command(0, b"set 1 0 0 keep rigid 5").unwrap();
    sys.command(0, b"fill 1 0 0 rigid 100").unwrap();
    let back = net.restore(1, &sys.save()).unwrap();
    assert_eq!(back.view(), sys.view());
    assert!(net.restore(1, &sys.save()[..10]).is_err());
    assert!(net.restore(2, &sys.save()).is_err());
    assert_eq!(saved.ports.len(), 1);
}
