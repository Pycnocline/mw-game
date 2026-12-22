//! 联机镜像：照服务端隔一阵给一次的姿态，画面走得平稳，轮子会转，车没了就收走。
mod common;

use common::{Yard, CAR};
use mw_fleet::{
    Controls, Fleet, Heading, Playback, SpaceKey, Spaces, Tune, VehicleBlocks, VehicleFrame,
    VehicleView,
};
use mw_world::{BlockPos, BlockRegistry, AIR};

fn frame(y: &Yard, key: SpaceKey, now_ms: u64, blocks: bool) -> VehicleFrame {
    let cells = y.spaces.get(key).unwrap().cells();
    let name = |id| y.registry.def(id).unwrap().name.clone();
    let blocks = blocks.then(|| VehicleBlocks {
        names: cells.iter().map(|(_, id)| name(*id)).collect(),
        cells: (0..)
            .zip(&cells)
            .map(|(i, (p, _))| ([p.x, p.y, p.z], i))
            .collect(),
    });
    let c = y.fleet.controls(key).unwrap();
    let view = VehicleView {
        key: key.0,
        revision: 1,
        core: y.fleet.core(key).map(|p| [p.x, p.y, p.z]),
        heading: y.fleet.heading(key).unwrap(),
        driver: Some(1),
        levers: [c.throttle, c.steer, c.lift],
        pose: y.fleet.pose(key).unwrap(),
        blocks,
    };
    VehicleFrame {
        now_ms,
        vehicles: vec![view],
        ..VehicleFrame::default()
    }
}

#[test]
fn the_mirror_follows_smoothly_and_clears_up() {
    for heading in [Heading::North, Heading::East] {
        let mut y = Yard::new();
        let core = y.car(CAR);
        let key = y.launch(core, heading).unwrap();
        y.fleet.control(
            key,
            Controls {
                throttle: 1.0,
                brake: false,
                manned: true,
                ..Controls::default()
            },
        );
        let (mut fleet, mut spaces) = (Fleet::new(Tune::default()), Spaces::new());
        let mut playback = Playback::default();
        let find = |n: &str| y.registry.lookup(n);
        let first = frame(&y, key, 1000, true);
        let stirred = playback.take(&mut fleet, &mut spaces, &y.catalog, &first, &find);
        assert!(stirred.contains(&core.chunk()));
        assert_eq!(playback.known(), [(key.0, 1)]);
        assert_eq!(
            spaces.get(key).unwrap().cells(),
            y.spaces.get(key).unwrap().cells()
        );

        let mut last = fleet.shown(key).unwrap().at;
        let mut most = 0f64;
        for step in 1..=33u64 {
            y.run(0.06);
            // 隔三次丢一次，网络不会那么准时。
            if step % 3 != 0 {
                let f = frame(&y, key, 1000 + step * 60, false);
                playback.take(&mut fleet, &mut spaces, &y.catalog, &f, &|n| {
                    y.registry.lookup(n)
                });
            }
            for _ in 0..4 {
                playback.show(&mut fleet, 0.015);
                let at = fleet.shown(key).unwrap().at;
                let hop: f64 = (0..3).map(|i| (at[i] - last[i]).powi(2)).sum();
                most = most.max(hop.sqrt());
                last = at;
            }
        }
        let real = y.fleet.pose(key).unwrap();
        let speed = real.velocity.iter().map(|v| v * v).sum::<f64>().sqrt();
        let behind: f64 = (0..3).map(|i| (real.at[i] - last[i]).powi(2)).sum();
        let (behind, even) = (behind.sqrt(), speed * 0.015);
        assert!(speed > 5.0, "{speed}");
        assert!(behind < speed * 0.3, "落后 {behind} 格，时速 {speed}");
        assert!(most < even * 1.6, "一帧跳了 {most} 格，匀速是 {even}");
        let sorted = |fleet: &Fleet| {
            let mut all = fleet.moving(key);
            all.sort_by_key(|m| (m.cell.x, m.cell.z));
            all
        };
        let wheels = sorted(&fleet);
        assert_eq!(wheels.len(), 4);
        let truth = sorted(&y.fleet);
        for (a, b) in wheels.iter().zip(&truth) {
            assert_eq!((a.gear, a.cell), (b.gear, b.cell));
            assert!((a.pose.at[1] - b.pose.at[1]).abs() < 0.3);
            assert!(a.roll > 0.0, "轮子倒着转");
        }

        let none = VehicleFrame {
            now_ms: 9000,
            ..VehicleFrame::default()
        };
        playback.take(&mut fleet, &mut spaces, &y.catalog, &none, &|_| None);
        assert!(fleet.is_empty() && spaces.get(key).is_none());
    }
}

#[test]
fn a_guess_shows_at_once_and_gives_way_to_the_server() {
    let mut y = Yard::new();
    let core = y.car(CAR);
    let key = y.launch(core, Heading::North).unwrap();
    let (mut fleet, mut spaces) = (Fleet::new(Tune::default()), Spaces::new());
    let mut playback = Playback::default();
    let mut take = |playback: &mut Playback, spaces: &mut Spaces, f: &VehicleFrame| {
        playback.take(&mut fleet, spaces, &y.catalog, f, &|n| y.registry.lookup(n));
    };
    take(&mut playback, &mut spaces, &frame(&y, key, 1000, true));
    let (at, old) = y.spaces.get(key).unwrap().cells()[0];
    let shown = |spaces: &Spaces| spaces.get(key).unwrap().get(at);

    // 先画出来；已经是那样就不用再猜。
    assert!(playback.guess(&mut spaces, key, at, AIR));
    assert!(!playback.guess(&mut spaces, key, at, AIR));
    assert_eq!(shown(&spaces), AIR);
    // 命令还在路上时到的旧方块不会让它闪回去。
    take(&mut playback, &mut spaces, &frame(&y, key, 1050, true));
    assert_eq!(shown(&spaces), AIR);
    // 被拒绝就换回去。
    playback.unguess(&mut spaces);
    assert_eq!(shown(&spaces), old);
    // 一直没有结果也换回去。
    assert!(playback.guess(&mut spaces, key, at, AIR));
    take(&mut playback, &mut spaces, &frame(&y, key, 9000, false));
    assert_eq!(shown(&spaces), old);

    // 服务端也改了：有了结果，之后不再换回去。
    assert!(playback.guess(&mut spaces, key, at, AIR));
    let mut done = frame(&y, key, 9050, true);
    if let Some(blocks) = &mut done.vehicles[0].blocks {
        blocks.cells.retain(|(p, _)| *p != [at.x, at.y, at.z]);
    }
    take(&mut playback, &mut spaces, &done);
    playback.unguess(&mut spaces);
    assert_eq!(shown(&spaces), AIR);
}

#[test]
fn cells_from_the_server_go_under_a_pending_guess() {
    let mut spaces = Spaces::new();
    let key = spaces.create(None);
    let [at, near] = [0, 1].map(|x| BlockPos::new(x, 0, 0));
    let [old, new] = [1, 2].map(mw_world::BlockId);
    let mut playback = Playback::default();
    let write = |playback: &mut Playback, spaces: &mut Spaces, p, block| {
        playback.withdraw(spaces, key);
        spaces.get_mut(key).unwrap().set(p, block);
        playback.recheck(spaces, key);
    };
    write(&mut playback, &mut spaces, at, old);
    assert!(playback.guess(&mut spaces, key, at, AIR));
    // 别人改了旁边一格：自己猜的照样画着，被拒时退回真的。
    write(&mut playback, &mut spaces, near, new);
    let shown = |spaces: &Spaces| [at, near].map(|p| spaces.get(key).unwrap().get(p));
    assert_eq!(shown(&spaces), [AIR, new]);
    playback.unguess(&mut spaces);
    assert_eq!(shown(&spaces), [old, new]);
}

#[test]
fn filling_a_hole_the_server_has_not_answered_yet_is_not_lost() {
    let mut spaces = Spaces::new();
    let key = spaces.create(None);
    let at = BlockPos::new(0, 0, 0);
    let [old, new] = [1, 2].map(mw_world::BlockId);
    let mut playback = Playback::default();
    let write = |playback: &mut Playback, spaces: &mut Spaces, block| {
        playback.withdraw(spaces, key);
        spaces.get_mut(key).unwrap().set(at, block);
        playback.recheck(spaces, key);
    };
    let shown = |spaces: &Spaces| spaces.get(key).unwrap().get(at);
    write(&mut playback, &mut spaces, old);
    // 挖开，没等回话就补上另一种。
    assert!(playback.guess(&mut spaces, key, at, AIR));
    assert!(playback.guess(&mut spaces, key, at, new));
    assert_eq!(shown(&spaces), new);
    // 服务端先告知挖开了：补的还在路上，不闪出缺口。
    write(&mut playback, &mut spaces, AIR);
    assert_eq!(shown(&spaces), new);
    write(&mut playback, &mut spaces, new);
    playback.unguess(&mut spaces);
    assert_eq!(shown(&spaces), new, "已有结果，不再换回去");

    // 两下都被拒绝：退回最初的，不是中间那个缺口。
    assert!(playback.guess(&mut spaces, key, at, AIR));
    assert!(playback.guess(&mut spaces, key, at, old));
    playback.unguess(&mut spaces);
    assert_eq!(shown(&spaces), new);
}
