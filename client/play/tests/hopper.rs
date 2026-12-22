//! 单机漏斗：箱子、漏斗、熔炉连成自动烧炼线；结果与帧长无关，拆掉漏斗掉出货物。

use mw_items::{ItemId, ItemStack};
use mw_play::{PackConfig, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};

fn sandbox() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    VoxelGame::open_with_packs(
        &Default::default(),
        None,
        7,
        cfg,
        Default::default(),
        PackConfig::sandbox_only(),
    )
    .unwrap()
}

fn step_ms(game: &mut VoxelGame, mut left: u64, frame: u64) {
    while left > 0 {
        let step = left.min(frame);
        game.frame(&FrameInput::default(), step as f32 / 1000.0);
        left -= step;
    }
}

fn place(g: &mut VoxelGame, at: BlockPos, name: &str) {
    let id = g.registry().lookup(name).unwrap();
    g.set_block(at, id).unwrap();
}

struct Line {
    input: BlockPos,
    fuel: BlockPos,
    furnace: BlockPos,
    under: BlockPos,
    output: BlockPos,
}

/// 原料箱经漏斗向下进炉，燃料漏斗从西侧送料，炉下漏斗把成品送进成品箱。
fn build(g: &mut VoxelGame) -> Line {
    for _ in 0..300 {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let p = g.player().body.pos;
    let at = |dy| {
        BlockPos::new(
            p.x.floor() as i32 + 2,
            p.y.floor() as i32 + dy,
            p.z.floor() as i32,
        )
    };
    let furnace = at(5);
    let line = Line {
        input: at(7),
        fuel: BlockPos::new(furnace.x - 1, furnace.y, furnace.z),
        furnace,
        under: at(4),
        output: at(3),
    };
    place(g, line.output, "base:chest");
    place(g, line.under, "base:hopper_floor");
    place(g, line.furnace, "base:furnace");
    place(g, line.fuel, "base:hopper_east");
    place(g, at(6), "base:hopper_floor");
    place(g, line.input, "base:chest");
    step_ms(g, 16, 16);
    line
}

fn give(g: &mut VoxelGame, at: BlockPos, item: &str, count: u32) {
    let id: ItemId = g.items().id(item).unwrap();
    let chest = g.chest_at(at).unwrap();
    chest
        .write()
        .unwrap()
        .set_slot(0, Some(ItemStack::new(id, count)));
}

fn counts(g: &mut VoxelGame, line: &Line) -> (u32, u32, u32) {
    let id = |n: &str| g.items().id(n).unwrap().0;
    let (sand, glass) = (id("sand"), id("glass"));
    let made = g
        .chest_at(line.output)
        .unwrap()
        .read()
        .unwrap()
        .count_of(glass);
    let left = g
        .chest_at(line.input)
        .unwrap()
        .read()
        .unwrap()
        .count_of(sand);
    let furnace = g.furnace_at(line.furnace).unwrap();
    let queued = furnace.read().unwrap().slot(0).map_or(0, |s| s.count);
    (left, queued, made)
}

#[test]
fn hoppers_run_a_furnace_line_independently_of_frame_length() {
    let mut seen = Vec::new();
    for frame in [50, 500] {
        let mut g = sandbox();
        let line = build(&mut g);
        give(&mut g, line.input, "sand", 6);
        give(&mut g, line.fuel, "coal", 1);
        step_ms(&mut g, 10_000, frame);
        let mid = counts(&mut g, &line);
        step_ms(&mut g, 30_000, frame);
        assert_eq!(counts(&mut g, &line), (0, 0, 6), "帧长 {frame}");
        seen.push(mid);
    }
    assert_eq!(seen[0], seen[1], "中途状态须一致");
}

#[test]
fn breaking_a_hopper_drops_its_contents() {
    let mut g = sandbox();
    let line = build(&mut g);
    give(&mut g, line.fuel, "sand", 9);
    let sand = g.items().id("sand").unwrap().0;
    g.set_block(line.fuel, AIR);
    let out = g.frame(&FrameInput::default(), 0.016);
    let dropped: Vec<_> = out.drops.iter().flat_map(|d| d.items.clone()).collect();
    assert_eq!(dropped, [(sand, 9)]);
    assert!(g.chest_at(line.fuel).is_none());
}

#[test]
fn every_hopper_block_listens_to_signals() {
    for name in mw_mod_containers::hopper::HOPPER_BLOCKS {
        assert!(mw_circuit::RECEIVERS.contains(&name), "{name}");
    }
}

/// 上箱经漏斗落进下箱，漏斗旁贴一根信号线，另一头是 `source`。返回（漏斗，下箱）。
fn drip(g: &mut VoxelGame, source: &[([i32; 3], &str)]) -> (BlockPos, BlockPos) {
    let line = build(g);
    let hopper = line.output.offset([4, 1, 0]);
    let (top, low) = (hopper.offset([0, 1, 0]), hopper.offset([0, -1, 0]));
    place(g, low, "base:chest");
    place(g, hopper, "base:hopper_floor");
    place(g, top, "base:chest");
    for &(at, name) in source {
        place(g, hopper.offset(at), name);
    }
    step_ms(g, 16, 16);
    give(g, top, "sand", 64);
    (hopper, low)
}

fn sand(g: &mut VoxelGame, at: BlockPos) -> u32 {
    let id = g.items().id("sand").unwrap().0;
    g.chest_at(at).unwrap().read().unwrap().count_of(id)
}

#[test]
fn a_lever_holds_the_hopper_and_lets_it_go() {
    let mut g = sandbox();
    let wired = [
        ([1, 0, 0], "base:signal_wire"),
        ([2, -1, 0], "base:stone"),
        ([2, 0, 0], "base:lever_on"),
    ];
    let (hopper, low) = drip(&mut g, &wired);
    step_ms(&mut g, 1_000, 50);
    let stuck = sand(&mut g, low);
    assert!(stuck <= 1, "接通前最多漏过一件：{stuck}");
    step_ms(&mut g, 4_000, 50);
    assert_eq!(sand(&mut g, low), stuck);
    place(&mut g, hopper.offset([2, 0, 0]), "base:lever");
    step_ms(&mut g, 4_000, 50);
    let moved = sand(&mut g, low) - stuck;
    assert!((9..=10).contains(&moved), "每 400 毫秒一件：{moved}");
}

#[test]
fn a_clock_gates_the_hopper_the_same_at_any_frame_length() {
    // 反相器接延时 4，每 500 毫秒一个来回。
    let clock = [
        ([1, 0, 0], "base:signal_wire"),
        ([2, 0, 0], "base:signal_inverter:west"),
        ([3, 0, 0], "base:signal_delay_4:west"),
        ([4, 0, 0], "base:signal_wire"),
        ([4, 0, 1], "base:signal_wire"),
        ([3, 0, 1], "base:signal_wire"),
        ([2, 0, 1], "base:signal_wire"),
        ([1, 0, 1], "base:signal_wire"),
    ];
    let mut seen = Vec::new();
    for frame in [50, 500] {
        let mut g = sandbox();
        let (_, low) = drip(&mut g, &clock);
        step_ms(&mut g, 20_000, frame);
        seen.push(sand(&mut g, low));
    }
    assert_eq!(seen[0], seen[1]);
    assert!((10..40).contains(&seen[0]), "有时停有时走：{seen:?}");
}
