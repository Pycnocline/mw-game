#![cfg(feature = "vault")]
//! 订单接通电的真实机器：按配方出货回库网；中途断电、机器输入格堵住时停下，恢复后做完。

use mw_play::{disk_for, OrderState, PatternDraft, VaultFilter, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};

fn run(game: &mut VoxelGame, frames: usize, dt: f32) {
    for _ in 0..frames {
        game.frame(&FrameInput::default(), dt);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

/// 盘架、线缆、终端一排；供料口挨着粉碎机，粉碎机经电缆接发电机。
struct Rig {
    term: BlockPos,
    machine: BlockPos,
    generator: BlockPos,
    ore: u32,
    dust: u32,
}

fn place(g: &mut VoxelGame, at: BlockPos, name: &str) {
    let b = g.registry().lookup(name).unwrap();
    assert!(g.set_block(at, b).is_some(), "区块已加载：{name}");
}

fn power(g: &mut VoxelGame, rig: &Rig) {
    place(g, rig.generator, "base:generator");
    run(g, 2, 0.016);
    assert!(g.industry().unwrap().add_fuel(rig.generator, "coal", 20) > 0);
}

fn setup() -> (VoxelGame, Rig) {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::open(None, 2026, cfg).unwrap();
    run(&mut g, 300, 0.016);
    let f = g.player().body.pos;
    let base = BlockPos::new(
        f.x.floor() as i32 + 3,
        f.y.floor() as i32 + 6,
        f.z.floor() as i32,
    );
    let at = |dx: i32, dz: i32| base.offset([dx, 0, dz]);
    let rig = Rig {
        term: at(3, 0),
        machine: at(2, 2),
        generator: at(4, 2),
        ore: g.items().id("copper_ore").unwrap().0,
        dust: g.items().id("copper_dust").unwrap().0,
    };
    for (p, name) in [
        (at(0, 0), "base:vault_rack"),
        (at(1, 0), "base:vault_line_light"),
        (at(2, 0), "base:vault_line_light"),
        (rig.term, "base:vault_term"),
        (at(2, 1), "base:vault_port_feed"),
        (rig.machine, "base:crusher"),
        (at(3, 2), "base:cable"),
    ] {
        place(&mut g, p, name);
    }
    run(&mut g, 5, 0.016);
    let disk = disk_for("vault_disk_2").unwrap();
    g.vault()
        .unwrap()
        .racks()
        .insert(at(0, 0), 0, disk)
        .unwrap();
    let mut draft = PatternDraft {
        processing: true,
        ..PatternDraft::default()
    };
    draft.inputs[0] = Some((rig.ore, 2));
    draft.outputs[0] = Some((rig.dust, 3));
    let (card, _) = g.pattern_write(rig.term, &draft, true).unwrap();
    assert!(g.pattern_insert(at(2, 1), 0, card));
    assert_eq!(g.vault_put_item(rig.term, rig.ore, 16), 16);
    (g, rig)
}

fn stored(g: &mut VoxelGame, term: BlockPos, key: u32) -> u64 {
    let filter = VaultFilter {
        items: true,
        ..Default::default()
    };
    let lines = g.vault_lines(term, &filter).unwrap();
    lines.iter().find(|l| l.key == key).map_or(0, |l| l.count)
}

/// 推进到订单进入 `want`，超过两分钟游戏时间算失败。
fn until(g: &mut VoxelGame, term: BlockPos, want: OrderState) {
    for _ in 0..1200 {
        if g.order_list(term)[0].state == want {
            return;
        }
        run(g, 1, 0.1);
    }
    panic!("没等到 {want:?}，当前 {:?}", g.order_list(term)[0]);
}

#[test]
fn a_powered_machine_fills_the_order_by_itself() {
    let (mut g, rig) = setup();
    power(&mut g, &rig);
    assert!(g.order_start(rig.term, rig.dust, 12));
    until(&mut g, rig.term, OrderState::Done);
    assert_eq!(stored(&mut g, rig.term, rig.dust), 12);
    assert_eq!(stored(&mut g, rig.term, rig.ore), 8);
}

#[test]
fn an_order_stops_without_power_and_finishes_when_it_returns() {
    let (mut g, rig) = setup();
    power(&mut g, &rig);
    assert!(g.order_start(rig.term, rig.dust, 12));
    run(&mut g, 3, 0.1);
    g.set_block(rig.generator, AIR);
    run(&mut g, 100, 0.1);
    let order = g.order_list(rig.term)[0].clone();
    assert!(order.done < order.total);
    assert!(
        matches!(order.state, OrderState::NoPower | OrderState::Overdue),
        "{order:?}"
    );
    power(&mut g, &rig);
    until(&mut g, rig.term, OrderState::Done);
    assert_eq!(stored(&mut g, rig.term, rig.dust), 12);
    assert_eq!(stored(&mut g, rig.term, rig.ore), 8);
}

#[test]
fn a_full_machine_holds_the_batch_back_until_there_is_room() {
    let (mut g, rig) = setup();
    let item = g.industry().unwrap().items().id("copper_ore").unwrap().0;
    let filled = g
        .industry()
        .unwrap()
        .with_machine(rig.machine, |m| m.input.insert(item, u32::MAX))
        .unwrap();
    assert!(g.order_start(rig.term, rig.dust, 6));
    run(&mut g, 5, 0.1);
    assert_eq!(g.order_list(rig.term)[0].state, OrderState::OutputFull);
    assert_eq!(stored(&mut g, rig.term, rig.ore), 12, "料扣在订单里");
    g.industry()
        .unwrap()
        .with_machine(rig.machine, |m| m.input.extract(item, filled))
        .unwrap();
    power(&mut g, &rig);
    until(&mut g, rig.term, OrderState::Done);
    assert_eq!(stored(&mut g, rig.term, rig.dust), 6);
}
