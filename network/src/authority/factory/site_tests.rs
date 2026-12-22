//! 站点宿主在服务端的装配：基因实验室终端放下即建站，命令生效，拆除后站点退出。

use super::domain_tests::{plan, registry};
use super::*;
use crate::authority::pack_wire;
use mw_world::{BlockDef, BlockRegistry, Chunk, AIR};

const TERMINAL: BlockPos = BlockPos::new(3, 1, 1);

fn host_with_terminal(placed: bool) -> (FactoryHost, mw_world::BlockId) {
    let mut reg = registry();
    let block = reg.lookup(mw_packs::LAB_TERMINAL_BLOCK).unwrap_or_else(|| {
        reg.register(BlockDef::solid(mw_packs::LAB_TERMINAL_BLOCK, 0))
            .unwrap()
    });
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    let mut host = FactoryHost::open(&reg, items, &recipes, 1, None, 0).expect("factory");
    let mut chunk = Chunk::filled(AIR);
    if placed {
        chunk.set(TERMINAL.local(), block);
    }
    let snap = TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
    };
    host.step(&snap, &BTreeMap::from([([0, 0, 0], 1)]), 0)
        .unwrap();
    (host, block)
}

#[test]
fn terminal_placement_creates_a_station_that_takes_commands() {
    let (mut host, _) = host_with_terminal(true);
    let sites = host.state_mut().sites.as_mut().expect("站点宿主已装配");
    let target = mw_packs::pack_sites().sites[0].target;
    // 站点存在：入库 40 单位水成功。没有站点时命令会被拒绝。
    sites
        .command(target, "stock", TERMINAL, "water 40")
        .unwrap();
}

#[test]
fn without_a_terminal_commands_are_rejected() {
    let (mut host, _) = host_with_terminal(false);
    let sites = host.state_mut().sites.as_mut().expect("站点宿主已装配");
    let target = mw_packs::pack_sites().sites[0].target;
    assert!(sites
        .command(target, "stock", TERMINAL, "water 40")
        .is_err());
}

#[test]
fn the_terminal_answers_with_its_page_and_takes_button_presses() {
    use mw_mod_factory::{apply_in, check_in, FactoryOp, FactoryStage, Intent, Kind};
    let (mut host, _) = host_with_terminal(true);
    let at = [TERMINAL.x, TERMINAL.y, TERMINAL.z];
    let page = |host: &FactoryHost| {
        let data = host.window_data(at).expect("站点页");
        mw_packs::SitePage::decode(&data).expect("可解码")
    };
    assert_eq!(page(&host).kind, "lab");
    let press = |item: &str| Intent {
        expect_rev: None,
        op: FactoryOp {
            kind: Kind::Configure,
            pos: at,
            item: item.into(),
            n: 1,
        },
    };
    let before = page(&host);
    assert!(check_in(&host.view(), &press("site:no_such_button")).is_err());
    let checked = check_in(&host.view(), &press("site:power_on")).unwrap();
    let mut stage = FactoryStage::default();
    apply_in(&host.view(), &mut stage, &checked.plan).unwrap();
    host.commit(&stage).unwrap();
    assert_eq!(host.rev(), 1);
    assert_eq!(page(&host).kind, before.kind);
}

/// 汁嘴挨着枫原木：放下时查到周围方块，10 分钟后取到 1 个 1/4 份树液；旁边没有原木则什么都不出。
#[test]
fn a_sap_tap_reads_its_neighbours_through_the_host() {
    for (log_beside, expected) in [(true, Some("1")), (false, None)] {
        let mut reg = registry();
        let [tap, log] = ["base:sap_tap", "base:log_maple"].map(|n| {
            reg.lookup(n)
                .unwrap_or_else(|| reg.register(BlockDef::solid(n, 0)).unwrap())
        });
        let (items, recipes) = pack_wire::build(&plan()).unwrap();
        let mut host = FactoryHost::open(&reg, items, &recipes, 1, None, 0).expect("factory");
        let mut chunk = Chunk::filled(AIR);
        chunk.set(TERMINAL.local(), tap);
        if log_beside {
            chunk.set(TERMINAL.offset([1, 0, 0]).local(), log);
        }
        let snap = TerrainSnapshot {
            log: Default::default(),
            placements: 0,
            chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
        };
        host.step(&snap, &BTreeMap::from([([0, 0, 0], 1)]), 0)
            .unwrap();
        let sites = host.state_mut().sites.as_mut().expect("站点宿主已装配");
        sites.advance(600_000).unwrap();
        let got = sites.command(mw_packs::FARM_DEVICES_ID, "take", TERMINAL, "");
        assert_eq!(
            got.ok().map(|b| String::from_utf8(b).unwrap()).as_deref(),
            expected
        );
    }
}

mod bench;
mod parity;
/// 集雨桶：宿主报下雨后进水（30 秒 1 个 1/4 份），不下雨不进。
#[test]
fn a_rain_catcher_hears_the_weather_from_the_host() {
    let mut reg = registry();
    let block = reg.lookup("base:rain_catcher").unwrap_or_else(|| {
        reg.register(BlockDef::solid("base:rain_catcher", 0))
            .unwrap()
    });
    let (items, recipes) = pack_wire::build(&plan()).unwrap();
    let mut host = FactoryHost::open(&reg, items, &recipes, 1, None, 0).expect("factory");
    let mut chunk = Chunk::filled(AIR);
    chunk.set(TERMINAL.local(), block);
    let snap = TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
    };
    let revs = BTreeMap::from([([0, 0, 0], 1)]);
    host.set_raining(true);
    host.step(&snap, &revs, 0).unwrap();
    let sites = host.state_mut().sites.as_mut().expect("站点宿主已装配");
    sites.advance(60_000).unwrap();
    let got = sites
        .command(mw_packs::FARM_DEVICES_ID, "take", TERMINAL, "")
        .unwrap();
    assert_eq!(got, b"2");
}

/// 放下一个站点方块并跑第一步的宿主。
fn host_with_block(name: &'static str) -> (FactoryHost, TerrainSnapshot) {
    let mut reg = registry();
    let block = reg
        .lookup(name)
        .unwrap_or_else(|| reg.register(BlockDef::solid(name, 0)).unwrap());
    // 种子物品来自农耕包，这里要装全部玩法包。
    let all = mw_runtime::PackPlan {
        ordered: mw_packs::builtin().manifests(),
    };
    let (items, recipes) = pack_wire::build(&all).unwrap();
    let mut host = FactoryHost::open(&reg, items, &recipes, 1, None, 0).expect("factory");
    let mut chunk = Chunk::filled(AIR);
    chunk.set(TERMINAL.local(), block);
    let snap = TerrainSnapshot {
        log: Default::default(),
        placements: 0,
        chunks: BTreeMap::from([(ChunkPos::new(0, 0, 0), chunk)]),
    };
    host.step(&snap, &BTreeMap::from([([0, 0, 0], 1)]), 0)
        .unwrap();
    (host, snap)
}

/// 联机的取出与放入走同一套工厂操作：出货盘里的东西取走后盘就空了，种子能放进温室。
#[test]
fn a_station_tray_can_be_taken_from_and_seeds_put_in() {
    use mw_mod_factory::{apply_in, check_in, FactoryOp, FactoryStage, Intent, Kind};
    let at = [TERMINAL.x, TERMINAL.y, TERMINAL.z];
    let run = |host: &mut FactoryHost, kind, item: &str| {
        let intent = Intent {
            expect_rev: None,
            op: FactoryOp {
                kind,
                pos: at,
                item: item.into(),
                n: 1,
            },
        };
        let checked = check_in(&host.view(), &intent).unwrap();
        let mut stage = FactoryStage::default();
        apply_in(&host.view(), &mut stage, &checked.plan).unwrap();
        host.commit(&stage).unwrap();
    };
    let keys = |host: &FactoryHost| {
        let page = mw_packs::SitePage::decode(&host.window_data(at).expect("站点页"));
        let actions = page.expect("可解码").actions;
        actions.into_iter().map(|a| a.key).collect::<Vec<_>>()
    };
    let (mut host, snap) = host_with_block("base:nursery_t2");
    let sites = host.state_mut().sites.as_mut().expect("站点宿主已装配");
    for (op, args) in [("water", "1"), ("load", "base:sapling base:sapling_maple")] {
        sites
            .command(mw_packs::FARM_DEVICES_ID, op, TERMINAL, args)
            .unwrap();
    }
    host.step(&snap, &BTreeMap::from([([0, 0, 0], 1)]), 180_000)
        .unwrap();
    assert!(keys(&host).iter().any(|k| k == "take:sapling:1"));
    run(&mut host, Kind::Take, "sapling");
    assert!(!keys(&host).iter().any(|k| k.starts_with("take:")));

    let (mut host, _) = host_with_block("base:greenhouse_t3");
    assert!(!keys(&host).iter().any(|k| k == "unbank"));
    run(&mut host, Kind::Insert, "seed_wheat");
    assert!(keys(&host).iter().any(|k| k == "unbank"));
}
