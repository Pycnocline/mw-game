//! 真实单机帧、地形事件和目录存档。切断电缆、拆管、卸盘均经过同一个宿主。
use super::common::{cfg, pump_pos, run};
use mw_items::PlayerInv;
use mw_play::default_items;
use mw_play::{disk_for, Mode, Survival, VoxelGame};
use mw_runtime::{CommandError, RawCmd};
use mw_world::{BlockPos, BlockRegistry, AIR};
use std::path::PathBuf;
use std::time::Duration;

struct Save(PathBuf, i64);
impl Save {
    fn create(key: &str) -> (Self, VoxelGame) {
        Self::create_seeded(key, 7)
    }
    fn create_seeded(key: &str, seed: i64) -> (Self, VoxelGame) {
        let path = std::env::temp_dir().join(format!("mw-host-{key}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        let mut game = VoxelGame::open(Some(path.clone()), seed, cfg()).unwrap();
        run(&mut game, 300);
        (Self(path, seed), game)
    }
    fn reopen(&self, pos: BlockPos) -> VoxelGame {
        let mut g = VoxelGame::open(Some(self.0.clone()), self.1, cfg()).unwrap();
        for _ in 0..2000 {
            g.frame(&Default::default(), 0.);
            if (-3..=3).all(|dx| g.block(pos.offset([dx, 0, 0])).is_some()) {
                return g;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("区块未流入");
    }
}
impl Drop for Save {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn place(g: &mut VoxelGame, p: BlockPos, key: &str) {
    let id = g.registry().lookup(&format!("base:{key}")).unwrap();
    g.set_block(p, id).unwrap();
}

fn command(g: &VoxelGame, op: u64, p: BlockPos, verb: &str, params: &str) -> RawCmd {
    let target = if verb == "fuel" {
        "base:block_power"
    } else {
        "base:machine"
    };
    RawCmd {
        player: 1,
        op,
        expected_revision: g.production_revision(target).unwrap(),
        target: target.into(),
        payload: format!("{verb} {} {} {} {params}", p.x, p.y, p.z).into_bytes(),
    }
}

#[test]
fn kiln_uses_the_real_grid_and_restores_heat_receipts_and_rack_timers() {
    let (save, mut g) = Save::create("kiln");
    let origin = pump_pos(&g).offset([1, 3, 0]);
    let at = |dx| origin.offset([dx, 0, 0]);
    for (dx, key) in [
        (-3, "generator"),
        (-2, "cable"),
        (-1, "kiln_port"),
        (0, "kiln_ctrl"),
        (5, "cooling_rack"),
    ] {
        place(&mut g, at(dx), key);
    }
    for d in mw_mod_structure::kiln_bricks() {
        place(&mut g, origin.offset(d), "kiln_brick");
    }
    g.frame(&Default::default(), 0.);
    let before = g.production_snapshot();
    assert_eq!(
        (
            before.structures.formed,
            before.structures.tracked,
            before.power_terminals
        ),
        (1, 1, 1)
    );
    let fuel = command(&g, 1, at(-3), "fuel", "base:coal 4");
    let receipt = g.production_command(fuel.clone()).unwrap();
    assert_eq!(receipt.output, 4u32.to_le_bytes());
    let mut stale = fuel.clone();
    stale.op = 30;
    assert!(matches!(
        g.production_command(stale),
        Err(CommandError::Stale { .. })
    ));
    for (op, key, params, pos) in [
        (2, "furnace_bricks", "1", 0),
        (3, "furnace_order", "1 500", 0),
        (4, "rack_put", "3", 5),
    ] {
        g.production_command(command(&g, op, at(pos), key, params))
            .unwrap();
    }
    let charged = g.production_snapshot().fuel;
    g.frame(&Default::default(), 0.2505);
    let work = g.production_snapshot();
    assert_eq!((work.furnaces[0].temp_deg, work.racks[0].cooling), (25, 3));
    assert_eq!(charged - work.fuel, work.furnaces[0].energy_used);
    assert!(work.furnaces[0].energy_used > 0);
    g.save().unwrap();
    drop(g);
    let mut g = save.reopen(at(0));
    assert_eq!(g.production_snapshot().now_ms, work.now_ms);
    assert_eq!(g.production_snapshot().fuel, work.fuel);
    assert_eq!(g.production_command(fuel.clone()).unwrap(), receipt);
    assert_eq!(g.production_snapshot().fuel, work.fuel);
    let mut conflict = fuel;
    conflict.payload.push(b' ');
    assert_eq!(g.production_command(conflict), Err(CommandError::Conflict));
    g.frame(&Default::default(), 0.2495);
    let resumed = g.production_snapshot();
    assert_eq!(resumed.now_ms, before.now_ms + 500);
    assert_eq!(resumed.racks[0].cooled, 3);
    assert_eq!(resumed.furnaces[0].temp_deg, 50);
    g.set_block(at(-2), AIR);
    g.frame(&Default::default(), 0.4);
    let cut = g.production_snapshot();
    assert_eq!(cut.fuel, resumed.fuel);
    assert!(cut.furnaces[0].temp_deg < resumed.furnaces[0].temp_deg);
    place(&mut g, at(-2), "cable");
    for _ in 0..125 {
        g.frame(&Default::default(), 0.05);
    }
    assert_eq!(g.production_snapshot().furnaces[0].delivered, 1);
    g.set_block(at(1), AIR);
    g.frame(&Default::default(), 0.);
    assert_eq!(g.production_snapshot().structures.formed, 0);
    assert!(g
        .production_command(command(&g, 6, at(0), "furnace_order", "1 500"))
        .is_err());
    g.set_block(at(0), AIR);
    g.set_block(at(5), AIR);
    g.frame(&Default::default(), 0.);
    let gone = g.production_snapshot();
    assert_eq!(gone.structures.tracked, 0);
    assert!(gone.furnaces.is_empty() && gone.racks.is_empty());
}

#[test]
fn broken_line_releases_only_its_stock_once_and_survival_collects_it_after_reload() {
    let (save, mut g) = Save::create("pipe");
    let p = pump_pos(&g).offset([0, -1, 0]);
    let at = |x| p.offset([x, 0, 0]);
    for (i, key) in ["crusher", "pipe_t0", "pipe_t0", "crusher"]
        .iter()
        .enumerate()
    {
        place(&mut g, at(i as i32), key);
    }
    g.frame(&Default::default(), 0.);
    let (items, _) = default_items().unwrap();
    let dust = items.id("copper_dust").unwrap();
    g.industry()
        .unwrap()
        .with_machine(at(0), |m| m.output.insert(dust.0, 8))
        .unwrap();
    g.frame(&Default::default(), 0.05);
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let transit = g.production_snapshot().items_in_transit;
    assert!(transit > 0);
    g.save().unwrap();
    drop(g);
    let mut g = save.reopen(at(3));
    assert_eq!(g.production_snapshot().items_in_transit, transit);
    g.set_block(at(0), AIR);
    g.set_block(at(1), AIR);
    g.frame_with(&Default::default(), 0.016, &mut s);
    let after = g.production_snapshot();
    assert_eq!((after.items_in_transit, after.loose_items), (0, 8));
    g.save().unwrap();
    drop(g);
    let mut g = save.reopen(at(0));
    assert_eq!(g.production_snapshot().loose_items, 8);
    for _ in 0..125 {
        g.frame_with(&Default::default(), 0.016, &mut s);
    }
    let received: u32 = s
        .inv
        .inv
        .slots()
        .iter()
        .flatten()
        .filter(|i| i.item == dust)
        .map(|i| i.count)
        .sum();
    assert_eq!((received, g.production_snapshot().loose_items), (8, 0));
}

#[test]
fn storage_disk_and_chest_survive_legacy_domain_import() {
    let (save, mut g) = Save::create("legacy");
    let p = pump_pos(&g).offset([1, 3, 0]);
    let at = |x| p.offset([x, 0, 0]);
    for (dx, key) in [
        (0, "vault_rack"),
        (1, "vault_line_light"),
        (2, "vault_term"),
        (3, "chest"),
    ] {
        place(&mut g, at(dx), key);
    }
    g.frame(&Default::default(), 0.);
    let ore = g.items().id("copper_ore").unwrap().0;
    let mut disk = disk_for("vault_disk_2").unwrap();
    disk.insert(ore, 321);
    g.vault().unwrap().racks().insert(at(0), 3, disk).unwrap();
    g.chest_at(at(3))
        .unwrap()
        .write()
        .unwrap()
        .give(mw_play::ChestStack::new(mw_items::ItemId(ore), 40));
    g.save().unwrap();
    drop(g);
    {
        use mw_save::{ChunkStore, DirStore, StateStore};
        let mut store = DirStore::open(&save.0, &mw_world::Registry::new()).unwrap();
        store.begin_batch();
        store.remove_state("runtime_local").unwrap();
        store.flush().unwrap();
    }
    let mut g = save.reopen(at(0));
    assert_eq!(
        g.vault()
            .unwrap()
            .racks()
            .disk(at(0), 3)
            .unwrap()
            .count(ore),
        321
    );
    assert_eq!(g.chest_at(at(3)).unwrap().read().unwrap().total(), 40);
    assert!(g.vault().unwrap().verdict(at(2)).unwrap().online());
    g.set_block(at(1), AIR);
    g.frame(&Default::default(), 0.);
    assert_eq!(
        g.vault()
            .unwrap()
            .racks()
            .disk(at(0), 3)
            .unwrap()
            .count(ore),
        321
    );
}

mod restore;
