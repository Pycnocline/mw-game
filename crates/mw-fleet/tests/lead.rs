//! 自己开的车在本机先走：按下马上动，网络慢也和服务端走在一起，画面不跳。
mod common;
mod slow_line;

use common::{Yard, CAR};
use mw_fleet::{Controls, Heading};
use mw_world::BlockPos;
use slow_line::{apart, go, still, Line, FRAME};

#[test]
fn a_press_moves_the_car_within_two_frames() {
    for delay in [0, 125, 300] {
        let mut l = Line::new(delay, 0);
        l.run(3.0, go(0.0, 0.0));
        let from = l.mine();
        l.frame(Some(go(1.0, 0.0)));
        l.frame(Some(go(1.0, 0.0)));
        let moved = apart(from, l.mine());
        assert!(moved > 1e-3, "单程 {delay} 毫秒，两帧后才动了 {moved} 格");
    }
}

#[test]
fn a_slow_line_drives_as_smoothly_as_a_fast_one() {
    for (delay, jitter) in [(0, 0), (125, 0), (125, 60), (300, 100)] {
        let mut l = Line::new(delay, jitter);
        l.run(2.0, go(0.0, 0.0));
        l.most = 0.0;
        l.run(2.0, go(1.0, 0.0));
        l.run(1.0, go(1.0, 0.8));
        l.run(1.0, go(0.6, -1.0));
        l.run(0.5, go(-1.0, 0.0));
        l.run(1.0, go(1.0, 0.0));
        println!("单程 {delay}+{jitter}：一帧最多偏 {:.3} 格", l.most);
        assert!(
            l.most < 0.12,
            "单程 {delay}+{jitter}：一帧跳了 {} 格",
            l.most
        );
        // 松手拉住刹车，停下来的地方两边一样。
        l.run(4.0, still());
        let off = apart(l.mine(), l.truth());
        assert!(off < 0.1, "停下后差 {off} 格");
    }
}

#[test]
fn getting_out_does_not_throw_the_car_back() {
    let mut l = Line::new(150, 30);
    l.run(2.0, go(0.0, 0.0));
    l.run(2.5, go(1.0, 0.0));
    l.most = 0.0;
    // 服务端晚一个单程才知道人下了车。
    for i in 0..500u64 {
        l.frame(None);
        if i * FRAME >= 150 && i * FRAME < 150 + FRAME {
            l.y.fleet.control(l.key, Controls::default());
        }
    }
    assert!(l.most < 0.3, "一帧跳了 {} 格", l.most);
    let off = apart(l.mine(), l.truth());
    assert!(off < 0.1, "停下后差 {off} 格");
}

/// 前面 `x` 处横着停一辆，或立一堵墙。
fn blocked(wall: bool, delay: u64) -> Line {
    let mut y = Yard::new();
    let x = CAR.x + 22;
    if wall {
        for (dy, dz) in (-3..4).flat_map(|dy| (-6..=6).map(move |dz| (dy, dz))) {
            y.set(BlockPos::new(x, CAR.y + dy, CAR.z + dz), y.id("base:stone"));
        }
    } else {
        let core = y.car(BlockPos::new(x, CAR.y, CAR.z));
        y.launch(core, Heading::North).unwrap();
    }
    Line::with(y, delay, 20)
}

#[test]
fn a_wall_and_a_parked_car_stop_it_on_both_sides() {
    for (wall, delay) in [(true, 0), (true, 125), (false, 0), (false, 125)] {
        let mut l = blocked(wall, delay);
        l.run(2.0, go(0.0, 0.0));
        l.most = 0.0;
        let from = l.mine();
        // 慢慢开过去顶着，不至于撞碎。
        l.run(4.0, go(0.25, 0.0));
        let (hit, most) = (apart(l.mine(), from), l.most);
        l.run(4.0, still());
        let off = apart(l.mine(), l.truth());
        println!(
            "墙 {wall} 单程 {delay}：走了 {hit:.1} 格，一帧最多偏 {most:.2}，停下后差 {off:.2}"
        );
        assert!(most < 0.35, "一帧跳了 {most} 格");
        assert!(off < 0.15, "停下后差 {off} 格");
    }
}

#[test]
fn a_wall_only_the_server_knows_does_not_leave_the_car_astray() {
    let mut l = blocked(true, 125);
    l.blind = Some(Yard::new());
    l.run(2.0, go(0.0, 0.0));
    l.run(5.0, go(0.3, 0.0));
    let off = apart(l.mine(), l.truth());
    println!("顶着看不见的墙时差 {off:.2}");
    assert!(off < 3.0, "顶着墙时差 {off} 格");
    l.run(6.0, still());
    let off = apart(l.mine(), l.truth());
    assert!(off < 0.15, "停下后差 {off} 格");
}
