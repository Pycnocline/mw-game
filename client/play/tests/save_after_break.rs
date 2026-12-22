//! 刚拆掉东西、下一帧还没跑就存档：从这份存档重开，或接着玩，都一件不少、一件不多。
#![cfg(feature = "factory")]

#[allow(dead_code)]
mod common;
use common::{cfg, pump_pos, run};
use mw_items::{ItemStack, PlayerInv};
use mw_play::{Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry, AIR};
use mw_worldgen::dimension::{DimensionDef, DimensionId};
use mw_worldgen::versioning::GeneratorPin;
use std::path::PathBuf;

const WATER: u32 = 1;

/// 箱子经两节管线供粉碎机，走到货在路上时停下。`deep` 时整条线建在额外维度。
struct Line {
    g: VoxelGame,
    dir: PathBuf,
    start: BlockPos,
    ore: u32,
}

impl Line {
    fn new(name: &str, keys: [&str; 4], deep: bool) -> Self {
        let dir = std::env::temp_dir().join(format!("mw-break-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut g = VoxelGame::open(Some(dir.clone()), 7, cfg()).unwrap();
        run(&mut g, 60);
        if deep {
            let id = DimensionId::parse("pack:deep").unwrap();
            let pin = GeneratorPin::default();
            let spawn = None;
            g.create_dimension(DimensionDef {
                id: id.clone(),
                pin,
                spawn,
            })
            .unwrap();
            g.switch_dimension(&id).unwrap();
            run(&mut g, 60);
        }
        let start = pump_pos(&g).offset([0, 4, 0]);
        for (x, key) in keys.into_iter().enumerate() {
            let id = g.registry().lookup(key).unwrap();
            g.set_block(start.offset([x as i32, 0, 0]), id).unwrap();
        }
        g.frame(&FrameInput::default(), 0.0);
        let ore = g.items().id("copper_ore").unwrap().0;
        Self { g, dir, start, ore }
    }

    fn at(&self, x: i32) -> BlockPos {
        self.start.offset([x, 0, 0])
    }

    fn walk(&mut self, frames: u32) -> u32 {
        let mut dropped = 0;
        for _ in 0..frames {
            let out = self.g.frame(&FrameInput::default(), 0.01);
            let items = out.drops.iter().flat_map(|d| &d.items);
            dropped += items.map(|i| i.1).sum::<u32>();
        }
        dropped
    }

    /// 箱子、机器、管线与地上一共还有多少矿。
    fn ore(&mut self) -> u32 {
        let (ore, from, to) = (self.ore, self.at(0), self.at(3));
        let chest = self.g.chest_at(from);
        let chest = chest.map_or(0, |c| c.read().unwrap().count_of(ore));
        let ground = self.g.loose_items().filter(|d| d.item == ore);
        let ground = ground.map(|d| d.count).sum::<u32>();
        let ind = self.g.industry().unwrap();
        let machine = ind.with_machine(to, |m| m.input.count(ore)).unwrap_or(0);
        chest + ground + machine + ind.pipes().in_transit()
    }

    /// 丢掉内存里的世界，从刚才那份存档重开，等这条线所在的区块回来。
    fn reopen(mut self) -> Self {
        drop(self.g);
        self.g = VoxelGame::open(Some(self.dir.clone()), 7, cfg()).unwrap();
        for _ in 0..500 {
            self.g.frame(&FrameInput::default(), 0.0);
            if (0..4).all(|x| self.g.block(self.at(x)).is_some()) {
                return self;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        panic!("区块没有回来");
    }

    fn end(self) {
        drop(self.g);
        let _ = std::fs::remove_dir_all(self.dir);
    }
}

/// 拆掉第 `victim` 格就存档，返回接着玩与重开各剩多少矿。
fn ore_left(victim: i32, deep: bool) -> [u32; 2] {
    let keys = ["base:chest", "base:pipe_t0", "base:pipe_t0", "base:crusher"];
    let play_on = |reopen: bool| {
        let name = format!("{victim}-{deep}-{reopen}");
        let mut line = Line::new(&name, keys, deep);
        let ore = mw_items::ItemId(line.ore);
        let chest = line.g.chest_at(line.at(0)).unwrap();
        chest.write().unwrap().give(ItemStack::new(ore, 20));
        line.walk(200);
        assert!(line.ore() == 20, "存档前就不对");
        line.g.set_block(line.at(victim), AIR).unwrap();
        // 连存两次：第二次不能再结算一遍。
        line.g.save().unwrap();
        line.g.save().unwrap();
        if reopen {
            line = line.reopen();
        }
        let left = line.walk(20) + line.ore();
        line.end();
        left
    };
    [play_on(false), play_on(true)]
}

#[test]
fn a_machine_a_pipe_or_a_chest_broken_right_before_a_save_loses_nothing() {
    for victim in [0, 1, 3] {
        assert_eq!(ore_left(victim, false), [20, 20], "拆第 {victim} 格");
    }
}

#[test]
fn it_holds_in_an_extra_dimension_too() {
    for victim in [0, 3] {
        assert_eq!(ore_left(victim, true), [20, 20], "拆第 {victim} 格");
    }
}

/// 储罐拆掉就洒光，重开后剩下的储罐里不多不少；洒出的量仍在下一帧交给宿主。
#[test]
fn a_tank_broken_right_before_a_save_spills_once() {
    let keys = [
        "base:tank",
        "base:fluid_pipe_t0",
        "base:fluid_pipe_t0",
        "base:tank",
    ];
    let mut line = Line::new("tank", keys, false);
    let tank = line.g.tank_at(line.at(0)).unwrap();
    tank.write().unwrap().fill(WATER, 1000).unwrap();
    line.walk(100);
    line.g.set_block(line.at(3), AIR).unwrap();
    line.g.save().unwrap();
    let out = line.g.frame(&FrameInput::default(), 0.0);
    let spilled: u32 = out.drops.iter().flat_map(|d| &d.fluids).map(|f| f.1).sum();
    let held = |l: &mut Line| {
        let kept =
            l.g.tank_at(l.at(0))
                .map_or(0, |t| t.read().unwrap().amount());
        kept + l.g.production_snapshot().fluid_in_transit
    };
    let kept = held(&mut line);
    assert!(spilled > 0, "拆掉的储罐里有水");
    assert_eq!(kept + spilled, 1000);
    let mut line = line.reopen();
    assert_eq!(held(&mut line), kept);
    line.end();
}

/// 工厂对同一批变化只处理一遍：存档时已经看过的“拆掉又放回”，下一帧不能再清空新机器。
#[test]
fn a_change_seen_by_the_save_is_not_replayed_on_the_next_frame() {
    let mut line = Line::new("replay", ["base:crusher"; 4], false);
    let (at, ore) = (line.at(0), line.ore);
    let crusher = line.g.registry().lookup("base:crusher").unwrap();
    line.g.set_block(at, AIR).unwrap();
    line.g.set_block(at, crusher).unwrap();
    line.g.save().unwrap();
    let put = |m: &mut mw_machine::Machine| m.output.insert(ore, 20);
    line.g.industry().unwrap().with_machine(at, put).unwrap();
    line.g.frame(&FrameInput::default(), 0.0);
    let (ind, cell) = (line.g.industry().unwrap(), at);
    assert_eq!(ind.with_machine(cell, |m| m.output.count(ore)), Some(20));
    line.end();
}

#[test]
fn breaking_without_survival_rules_gives_nothing_back() {
    let mut line = Line::new("creative", ["base:crusher"; 4], false);
    let (at, ore) = (line.at(0), line.ore);
    let (items, _) = mw_play::default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Creative,
    };
    line.g.frame_with(&FrameInput::default(), 0.0, &mut s);
    let put = |m: &mut mw_machine::Machine| m.output.insert(ore, 20);
    line.g.industry().unwrap().with_machine(at, put).unwrap();
    line.g.set_block(at, AIR).unwrap();
    line.g.save().unwrap();
    line.g.frame_with(&FrameInput::default(), 0.0, &mut s);
    assert_eq!(line.g.loose_items().count(), 0);
    line.end();
}

/// 刚放下的漏斗不用等下一帧、也不用开窗口，重开后照样搬货。
#[test]
fn a_hopper_placed_right_before_a_save_works_after_reopening() {
    let mut line = Line::new("hopper", ["base:chest"; 4], false);
    let (top, mid, low) = (
        line.at(0),
        line.at(0).offset([0, -1, 0]),
        line.at(0).offset([0, -2, 0]),
    );
    let ore = mw_items::ItemId(line.ore);
    for (at, key) in [(low, "base:chest"), (mid, "base:hopper_floor")] {
        let id = line.g.registry().lookup(key).unwrap();
        line.g.set_block(at, id).unwrap();
    }
    let chest = line.g.chest_at(top).unwrap();
    chest.write().unwrap().give(ItemStack::new(ore, 5));
    line.g.save().unwrap();
    let mut line = line.reopen();
    line.walk(400);
    let chest = line.g.chest_at(low).unwrap();
    assert_eq!(chest.read().unwrap().count_of(ore.0), 5);
    line.end();
}
