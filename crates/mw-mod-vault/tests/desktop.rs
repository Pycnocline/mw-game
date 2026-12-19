//! 同一操作经桌面库网接口和底座命令执行，额外验证断线与整盘取回。
use mw_mod_vault::{disk_for, Network, VaultModule, VaultSnapshot, VAULT_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};
use mw_vault::media::Medium;
use mw_vault::register_vault_blocks;
use mw_world::{BlockPos, BlockRegistry, Registry, WorldEvent, AIR};

const BUILD: [&str; 4] = [
    "place 0 0 0 vault_line_light",
    "place -1 0 0 vault_rack",
    "place 1 0 0 vault_term",
    "disk_add -1 0 0 item 1",
];

fn world(threads: usize, enabled: bool) -> World {
    let mut m = ModuleSet::new();
    m.add(VaultModule);
    if !enabled {
        m.disable(VAULT_ID);
    }
    m.build(WorldConfig {
        threads,
        ..Default::default()
    })
    .unwrap()
}

fn req(w: &World, text: &str) -> RawCmd {
    let revision = w.revision(VAULT_ID).unwrap();
    RawCmd {
        player: 1,
        op: revision + 1,
        expected_revision: revision,
        target: VAULT_ID.into(),
        payload: text.as_bytes().to_vec(),
    }
}

fn cmd(w: &mut World, text: &str) -> u64 {
    let r = w.submit(req(w, text)).unwrap();
    match r.output.len() {
        0 => 0,
        4 => u32::from_le_bytes(r.output.try_into().unwrap()) as u64,
        _ => u64::from_le_bytes(r.output.try_into().unwrap()),
    }
}

fn snapshot(w: &World) -> &VaultSnapshot {
    w.snapshot::<VaultSnapshot>().unwrap().1
}

fn setup(threads: usize) -> World {
    let mut w = world(threads, true);
    assert!(w.handle("item", "base:vault_disk_fluid_4").is_some());
    assert!(w.handle("block", "base:vault_rack").is_some());
    for text in BUILD {
        cmd(&mut w, text);
    }
    w
}

#[test]
fn desktop_and_runtime_match_while_disconnected_and_reconnected() {
    let mut blocks = Registry::new();
    register_vault_blocks(&mut blocks).unwrap();
    let mut net = Network::new(&blocks);
    let at = |x| BlockPos::new(x, 0, 0);
    let change = |x, key: &str| WorldEvent::BlockChanged {
        pos: at(x),
        old: AIR,
        new: blocks.lookup(key).unwrap(),
    };
    let map = mw_world::World::new();
    let line = change(0, "base:vault_line_light");
    net.apply(
        &map,
        &[
            line,
            change(-1, "base:vault_rack"),
            change(1, "base:vault_term"),
        ],
    );
    net.racks()
        .insert(at(-1), 0, disk_for("vault_disk_1").unwrap())
        .unwrap();
    let mut w = setup(1);
    let before = net.put(at(1), Medium::Item, 0, 6500).unwrap().unwrap();
    assert_eq!(before, 6000);
    assert_eq!(cmd(&mut w, "insert 1 1 0 0 item 0 6500"), before);
    net.apply(&map, &[change(0, "base:air")]);
    cmd(&mut w, "remove 0 0 0");
    assert!(net.take(at(1), Medium::Item, 0, 6, 6).is_none());
    let digest = w.digest();
    assert!(w.submit(req(&w, "extract 1 1 0 0 item 0 6")).is_err());
    assert_eq!(w.digest(), digest);
    net.apply(&map, &[line]);
    cmd(&mut w, BUILD[0]);
    let taken = net.take(at(1), Medium::Item, 0, 6, 6).unwrap().unwrap();
    assert_eq!(cmd(&mut w, "extract 1 1 0 0 item 0 6"), taken);
    assert_eq!(
        snapshot(&w).online_devices,
        net.site()
            .verdicts()
            .values()
            .filter(|x| x.online())
            .count()
    );
    assert_eq!(
        snapshot(&w).racks[0].used_items,
        net.racks().disk(at(-1), 0).unwrap().count(0)
    );
}

#[test]
fn save_round_trip_before_ticks_mounts_only_once() {
    let mut w = setup(1);
    cmd(&mut w, "disk_add -1 0 0 fluid 2");
    let put = req(&w, "insert 1 1 0 0 fluid 1 32000");
    let receipt = w.submit(put.clone()).unwrap();
    assert_eq!(w.submit(put.clone()).unwrap(), receipt);
    assert_eq!(cmd(&mut w, "remove -1 0 0"), 2);
    assert_eq!(snapshot(&w).detached[&2].1, 32000);
    assert!(snapshot(&w).disk_count == 0);
    let mut memory = MemoryStore::default();
    w.save(&mut memory).unwrap();
    let mut back = world(4, true);
    back.load(&mut memory).unwrap();
    assert_eq!(back.digest(), w.digest());
    assert_eq!(back.submit(put).unwrap(), receipt);
    cmd(&mut back, BUILD[1]);
    cmd(&mut back, "disk_mount -1 0 0 6 2");
    assert!(back.submit(req(&back, "disk_mount -1 0 0 7 2")).is_err());
    assert_eq!(cmd(&mut back, "extract 1 1 0 0 fluid 1 99999"), 32000);
    assert_eq!(cmd(&mut back, "disk_eject -1 0 0 6"), 0);
    back.save(&mut memory).unwrap();
    let mut off = world(2, false);
    assert_eq!(off.load(&mut memory).unwrap().kept_domains, vec![VAULT_ID]);
    assert!(off.snapshot::<VaultSnapshot>().is_none());
    off.advance(12).unwrap();
    off.save(&mut memory).unwrap();
    let mut on = world(1, true);
    on.load(&mut memory).unwrap();
    assert_eq!(snapshot(&on), snapshot(&back));
}

#[test]
fn deterministic_segments_threads_and_invalid_commands() {
    let run = |threads, steps: &[u64]| {
        let mut w = setup(threads);
        for text in [
            "disk_add -1 0 0 item 8",
            "place -2147483648 1 1 vault_term",
            "insert 1 1 0 0 item bad 20",
            "place 0 0 0 vault_term",
            "remove 1 0 0 extra",
        ] {
            let digest = w.digest();
            assert!(w.submit(req(&w, text)).is_err());
            assert_eq!(w.digest(), digest);
        }
        cmd(&mut w, "insert 1 1 0 0 item 0 42");
        cmd(&mut w, "extract 1 1 0 0 item 0 10");
        for ms in steps {
            w.advance(*ms).unwrap();
        }
        assert_eq!(w.step().unwrap().systems_run, 0);
        w.digest()
    };
    let expected = run(1, &[1000]);
    for t in [2, 4, 8] {
        assert_eq!(run(t, &[7, 43, 50, 900]), expected);
    }
}

#[test]
fn session_cannot_spoof_the_owner_or_swap_disks() {
    let mut w = setup(1);
    let digest = w.digest();
    for text in [
        "remove -1 0 0",
        "acl_set 1 7 31",
        "insert 1 1 0 0 item 8 55",
        "disk_eject -1 0 0 0",
    ] {
        let mut c = req(&w, text);
        c.player = 7;
        assert!(w.submit(c).is_err());
        assert_eq!(w.digest(), digest);
    }
}
