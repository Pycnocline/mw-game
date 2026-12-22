//! 大堆芯池水的蓝光随功率变，冷却塔的白汽随附近汽轮机的出力变，停了就归零。

mod grand_kit;

use grand_kit::{Site, GRAND, INLETS, OUTLETS, POOL, STEAM, WATER};
use mw_world::spectacle::{Spectacle, SpectacleKind};
use mw_world::BlockPos;

fn one(s: &Site, kind: SpectacleKind) -> Spectacle {
    let all = s.state.spectacles(&s.world);
    let mut found = all.iter().filter(|(_, x)| x.kind == kind);
    let (owner, seen) = *found.next().expect("有这种景象");
    assert_eq!(owner, seen.at);
    assert!(found.next().is_none());
    seen
}

#[test]
fn the_pool_glows_at_its_water_line_by_its_power() {
    let mut s = Site::open();
    s.pool(&STEAM);
    s.wake(1);
    // 池中心在控制器后面 9 格，格架顶层在下面 11 格：没有水时光在它上面一格。
    let dry = one(&s, SpectacleKind::PoolGlow);
    assert_eq!((dry.at, dry.permille), (POOL.offset([0, -10, 9]), 0));
    for y in -10..=-4 {
        s.put(POOL.offset([0, y, 9]), "control_console");
    }
    assert_eq!(one(&s, SpectacleKind::PoolGlow).at, POOL.offset([0, -4, 9]));

    // 控制器朝北。没有燃料棒进出，换料桥停着。
    let bridge = SpectacleKind::RefuelBridge { turn: 0 };
    let parked = one(&s, bridge);
    assert_eq!((parked.at, parked.permille), (POOL, 0));

    s.rods(576);
    for d in WATER {
        s.fill(d, "water", 8_000);
    }
    s.run(100, 1_000);
    assert_eq!(one(&s, bridge).permille, 1000);
    // 每秒升百分之一，露天最多四分之一；汽全堵着，但离自动停堆还早。
    s.run(100, 9_000);
    assert_eq!(one(&s, bridge).permille, 0, "装完五秒以后就不算了");
    assert_eq!(one(&s, SpectacleKind::PoolGlow).permille, 100);
    s.run(100, 20_000);
    assert_eq!(one(&s, SpectacleKind::PoolGlow).permille, 250);
}

#[test]
fn a_cooling_tower_steams_while_the_turbines_generate() {
    let mut s = Site::open();
    s.grand(&INLETS, &OUTLETS);
    s.wake(1);
    let mouth = POOL.offset([-20, 10, 0]);
    // 五格宽的镂空格栅：中间一行连着每隔一格的列。
    for x in -2i32..=2 {
        for z in -2i32..=2 {
            if z == 0 || x % 2 == 0 {
                s.put(mouth.offset([x, 0, z]), "cooling_tower");
            }
        }
    }
    s.flush();
    let idle = Spectacle {
        kind: SpectacleKind::Plume,
        at: mouth,
        radius: 3,
        permille: 0,
    };
    assert_eq!(one(&s, SpectacleKind::Plume), idle);
    // 机组朝西，是从北顺时针第三个朝向；停着也列出来，叶轮才知道要停下。
    let west = SpectacleKind::Rotor { turn: 3 };
    let still = one(&s, west);
    assert_eq!((still.at, still.permille), (GRAND, 0));

    for d in INLETS {
        s.fill(d, "steam", 8_000);
    }
    s.run(100, 1_000);
    assert!(one(&s, SpectacleKind::Plume).permille > 0);
    // 场上只有这一台，白汽的强弱就是它的出力。
    let spinning = one(&s, west).permille;
    assert_eq!(spinning, one(&s, SpectacleKind::Plume).permille);
    // 汽用完一秒以后就不冒了。
    s.run(100, 20_000);
    assert_eq!(one(&s, SpectacleKind::Plume), idle);

    assert_eq!(one(&s, west), still);

    s.put(mouth.offset([9, 0, 0]), "cooling_tower");
    s.flush();
    let all = s.state.spectacles(&s.world);
    let mouths: Vec<BlockPos> = all.iter().map(|(at, _)| *at).collect();
    assert_eq!(mouths.len(), 3, "一台机组，不相连的另算一个口：{mouths:?}");
}
