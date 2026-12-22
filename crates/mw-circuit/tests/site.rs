//! 用一个会把写入原样报回来的小世界核对电路规则：和宿主的用法相同。

use mw_circuit::*;
use mw_world::{BlockRegistry, Registry};
use std::collections::BTreeMap;

#[derive(Default)]
struct Land {
    site: Site,
    blocks: BTreeMap<Cell, Piece>,
    now: u64,
    writes: usize,
    signals: Vec<Change>,
}

impl Land {
    fn put(&mut self, cell: Cell, piece: Piece) {
        self.blocks.insert(cell, piece);
        self.site.edit(cell, Some(piece));
    }

    fn remove(&mut self, cell: Cell) {
        self.blocks.remove(&cell);
        self.site.edit(cell, None);
    }

    fn click(&mut self, cell: Cell) {
        let next = activate(self.blocks[&cell]).expect("可以右键");
        self.put(cell, next);
    }

    fn run_in(&mut self, ms: u64, slice: u64, feet: &[Cell]) {
        let end = self.now + ms;
        while self.now < end {
            self.now = end.min(self.now + slice);
            let out = self.site.advance(self.now, feet);
            self.signals.extend(out.signals);
            self.writes += out.writes.len();
            for (cell, piece) in out.writes {
                assert_ne!(self.blocks[&cell], piece, "没有变化不该写");
                self.put(cell, piece);
            }
        }
    }

    fn run(&mut self, ms: u64) {
        self.run_in(ms, 16, &[]);
    }

    /// 存档再读回，区块重新载入。
    fn reload(&mut self) {
        let bytes = self.site.save().unwrap();
        self.site = Site::load(&bytes).unwrap();
        assert_eq!(self.site.save().unwrap(), bytes);
        let all: Vec<_> = self.blocks.iter().map(|(&c, &p)| (c, p)).collect();
        self.site.load_chunk([0; 3], 32, &all);
    }
}

const LEVER: Piece = Piece::Switch(Switch::Lever, false);
const LEVER_ON: Piece = Piece::Switch(Switch::Lever, true);
const LAMP: Piece = Piece::Lamp(Look::Off);
const LAMP_ON: Piece = Piece::Lamp(Look::On);

/// 正面朝西，信号向东送出。
fn gate(g: Gate) -> Piece {
    Piece::Gate(g, Look::Off, 3)
}

/// 拉杆在 0，线从 1 铺到 `len`，末端接一盏灯。
fn line(len: i32) -> Land {
    let mut land = Land::default();
    land.put([0, 0, 0], LEVER);
    for x in 1..=len {
        land.put([x, 0, 0], Piece::Wire(0));
    }
    land.put([len + 1, 0, 0], LAMP);
    land.run(500);
    land
}

/// 每 `2 * (delay + 1)` 步一个周期的自振电路，灯贴在线上。
fn clock(land: &mut Land, z: i32, delay: u8) {
    land.put([1, 0, z], gate(Gate::Inverter));
    land.put([2, 0, z], gate(Gate::Delay(delay)));
    for (x, dz) in [(3, 0), (3, 1), (2, 1), (1, 1), (0, 1), (0, 0)] {
        land.put([x, 0, z + dz], Piece::Wire(0));
    }
    land.put([4, 0, z], LAMP);
}

#[test]
fn names_round_trip_and_every_state_drops_an_item() {
    let (items, _) = mw_sandbox::builtin().unwrap();
    for p in Piece::all() {
        let name = p.name();
        assert_eq!(Piece::parse(&name), Some(p));
        if !matches!(p, Piece::Receiver(_)) {
            let item = mw_sandbox::mapping::item_for_block(&items, &name);
            assert!(item.is_some(), "{name} 没有对应物品");
        }
    }
    let mut reg = mw_world::Registry::new();
    register_blocks(&mut reg).unwrap();
    let table = Pieces::of_registry(&reg);
    for p in Piece::all().filter(|p| !matches!(p, Piece::Door { .. } | Piece::Receiver(_))) {
        let id = table
            .id(p)
            .unwrap_or_else(|| panic!("{} 没有登记", p.name()));
        assert_eq!(table.get(id), Some(p));
    }
}

#[test]
fn lever_lights_a_far_lamp_and_colours_stay_apart() {
    let mut land = line(200);
    land.click([0, 0, 0]);
    land.put([5, 0, 1], Piece::Wire(1));
    land.put([5, 0, 2], LAMP);
    land.run(300);
    assert_eq!(land.blocks[&[201, 0, 0]], LAMP_ON);
    assert_eq!(land.blocks[&[5, 0, 2]], LAMP);
    land.remove([100, 0, 0]);
    land.run(300);
    assert_eq!(land.blocks[&[201, 0, 0]], LAMP);
    assert_eq!(land.site.level([99, 0, 0]), 15);
}

#[test]
fn button_releases_and_plate_follows_feet() {
    let mut land = Land::default();
    land.put([0, 0, 0], Piece::Switch(Switch::Button, false));
    land.put([1, 0, 0], LAMP);
    land.put([5, 0, 0], Piece::Switch(Switch::Plate, false));
    land.put([6, 0, 0], LAMP);
    land.run(300);
    land.click([0, 0, 0]);
    land.run_in(300, 16, &[[5, 0, 0]]);
    assert_eq!(land.blocks[&[1, 0, 0]], LAMP_ON);
    assert_eq!(land.blocks[&[6, 0, 0]], LAMP_ON);
    assert_eq!(land.blocks[&[5, 0, 0]], Piece::Switch(Switch::Plate, true));
    // 踩着和按着时存档，读回后照样松开。
    land.reload();
    land.run(BUTTON_STEPS * STEP_MS + 300);
    assert_eq!(
        land.blocks[&[0, 0, 0]],
        Piece::Switch(Switch::Button, false)
    );
    assert_eq!(land.blocks[&[5, 0, 0]], Piece::Switch(Switch::Plate, false));
    assert_eq!(land.blocks[&[1, 0, 0]], LAMP);
    assert_eq!(land.blocks[&[6, 0, 0]], LAMP);
}

#[test]
fn doors_follow_signal_changes_but_still_open_by_hand() {
    let mut land = line(3);
    let door = |upper, open| Piece::Door { upper, open };
    land.put([4, 0, 0], door(false, false));
    land.put([4, 1, 0], door(true, false));
    land.click([0, 0, 0]);
    land.run(300);
    assert_eq!(land.blocks[&[4, 0, 0]], door(false, true));
    assert_eq!(land.blocks[&[4, 1, 0]], door(true, true));
    // 通着信号时用手关上，不会自己弹开；断电时也不多写。
    land.put([4, 0, 0], door(false, false));
    land.put([4, 1, 0], door(true, false));
    land.run(600);
    land.reload();
    land.run(600);
    assert_eq!(land.blocks[&[4, 0, 0]], door(false, false));
    land.click([0, 0, 0]);
    land.run(300);
    land.click([0, 0, 0]);
    land.run(300);
    assert_eq!(land.blocks[&[4, 1, 0]], door(true, true));
}

#[test]
fn receivers_hear_each_rising_edge_once() {
    let mut land = Land::default();
    land.put([0, 0, 0], LEVER);
    land.put([1, 0, 0], Piece::Receiver(0));
    land.run(200);
    land.click([0, 0, 0]);
    land.run(500);
    let (cell, old, new) = ([1, 0, 0], 0, 15);
    assert_eq!(land.signals, [Change { cell, old, new }]);
}

#[test]
fn fast_clocks_show_busy_and_stop_writing_blocks() {
    let mut land = Land::default();
    for i in 0..40 {
        clock(&mut land, i * 3, 1);
    }
    land.run(1000);
    let settled = land.writes;
    assert_eq!(land.blocks[&[4, 0, 0]], Piece::Lamp(Look::Busy));
    land.run(10_000);
    assert_eq!(land.writes, settled, "快速翻转时不再换方块");
    land.remove([0, 0, 0]);
    land.run(1000);
    assert!(matches!(
        land.blocks[&[4, 0, 0]],
        Piece::Lamp(Look::On | Look::Off)
    ));
}

#[test]
fn frame_rate_reloads_and_unloading_do_not_change_the_result() {
    let build = || {
        let mut land = Land::default();
        for (i, d) in [1, 2, 4, 8, 8, 4].into_iter().enumerate() {
            clock(&mut land, i as i32 * 3, d);
        }
        land.put([0, 5, 0], LEVER_ON);
        land.put([1, 5, 0], gate(Gate::Latch));
        land.put([2, 5, 0], LAMP);
        land
    };
    let mut a = build();
    let mut b = build();
    let mut c = build();
    // 三边第一次推进都对准同一时刻。
    for land in [&mut a, &mut b, &mut c] {
        land.site.advance(0, &[]);
    }
    a.run_in(20_000, 7, &[]);
    b.run_in(20_000, 230, &[]);
    for _ in 0..10 {
        c.run_in(1000, 16, &[]);
        c.reload();
        c.site.unload_chunk([0; 3], 32);
        let before = c.writes;
        c.run_in(1000, 16, &[]);
        assert_eq!(c.writes, before, "没载入的区块不写方块");
        let all: Vec<_> = c.blocks.iter().map(|(&c, &p)| (c, p)).collect();
        c.site.load_chunk([0; 3], 32, &all);
    }
    assert_eq!(a.site.save(), b.site.save());
    assert_eq!(a.site.save(), c.site.save());
    assert_eq!(a.blocks[&[2, 5, 0]], LAMP_ON);
}

#[test]
fn blocks_changed_behind_the_saves_back_are_reconciled() {
    let mut land = line(5);
    land.click([0, 0, 0]);
    land.run(300);
    // 区块比电路存档新：线少了一格，拉杆已经关上，多出一盏灯。
    land.blocks.remove(&[3, 0, 0]);
    land.blocks.insert([0, 0, 0], LEVER);
    land.blocks.insert([2, 0, 1], LAMP_ON);
    land.reload();
    land.run(300);
    assert_eq!(land.site.level([2, 0, 0]), 0);
    assert_eq!(land.blocks[&[6, 0, 0]], LAMP);
    assert_eq!(land.blocks[&[2, 0, 1]], LAMP);
}

#[test]
fn each_look_of_the_lamp_has_its_own_textures() {
    let mut reg = Registry::new();
    register_blocks(&mut reg).unwrap();
    let slot = |look| {
        let id = reg.lookup(&Piece::Lamp(look).name()).unwrap();
        reg.def(id).unwrap().textures[0]
    };
    let slots = std::collections::BTreeSet::from([Look::Off, Look::On, Look::Busy].map(slot));
    assert_eq!(slots.len(), 3, "共用一格贴图就看不出灯亮没亮");
}
