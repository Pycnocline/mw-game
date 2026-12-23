//! 全局光照的行为：颜色会弹过来，墙不漏光，改了方块很快跟上，镜头不动时画面不跳。
//! 直接读受光贴图，不经过曝光和色调。没有能离屏渲染的设备时自动跳过。

mod lab;
mod lamp;

use lab::{floor, mean, Lab};

/// 露天的白地，远端立一堵墙。
fn wall(kind: u16) -> impl Fn(usize, usize, usize) -> (u16, u8) {
    move |_, y, z| match (y, z) {
        (0, _) => (1, 0),
        (1..=6, 12) => (kind, 0),
        _ => (0, 15),
    }
}

#[test]
fn a_red_wall_tints_the_floor_and_the_tint_follows_edits() {
    let Some(mut lab) = Lab::new(floor(0., 16.)) else {
        return;
    };
    // 天光本身偏蓝，所以看红减绿比没有墙时多出来多少。
    let tint = |light: &[[f32; 3]]| mean(light)[0] - mean(light)[1];
    lab.build(wall(0));
    let bare = tint(&lab.settle(60));
    lab.build(wall(2));
    let red = tint(&lab.settle(60)) - bare;
    eprintln!("红墙 {red:?}");
    assert!(red > 0.01, "没有带上墙的颜色");

    lab.build(wall(0));
    let goal = red * 0.1;
    let took = (1..200).find(|_| tint(&lab.frame()) - bare < goal);
    eprintln!("拆墙后 {took:?} 帧降到一成");
    assert!(took.is_some_and(|n| n <= 45));
}

#[test]
fn a_sealed_room_in_full_daylight_stays_dark() {
    let Some(mut lab) = Lab::new(floor(2., 14.)) else {
        return;
    };
    lab.build(|x, y, z| {
        let shell = y == 0 || y == 7 || [1, 14].contains(&x) || [1, 14].contains(&z);
        match (shell, (2..14).contains(&x) && (2..14).contains(&z) && y < 7) {
            (true, _) => (1, 0),
            (false, inside) => (0, if inside { 0 } else { 15 }),
        }
    });
    let light = lab.settle(40);
    let most = light.iter().flatten().fold(0f32, |a, &b| a.max(b));
    eprintln!("密室里最亮 {most}");
    assert!(most < 0.003, "漏光 {most}");
}

/// 棚子底下看得见的天少，要比露天暗得多。
#[test]
fn a_roof_darkens_what_it_covers() {
    let Some(mut lab) = Lab::new(floor(0., 16.)) else {
        return;
    };
    let roof = |on: bool| {
        move |x: usize, y, z: usize| match y {
            // 用黑的，免得棚边晒到的阳光弹进来。
            0 => (3, 0),
            4 if on => (3, 0),
            1..=3 if on => (0, 14 - x.min(15 - x).min(z).min(15 - z) as u8),
            _ => (0, 15),
        }
    };
    lab.build(roof(false));
    let open = mean(&lab.settle(40));
    lab.build(roof(true));
    let covered = mean(&lab.settle(80));
    eprintln!("露天 {open:?}，棚下 {covered:?}");
    let darker = |(c, o): (&f32, &f32)| *c < o * 0.5;
    assert!(covered.iter().zip(&open).all(darker), "棚下没有变暗");
}

#[test]
fn a_still_picture_does_not_flicker() {
    let Some(mut lab) = Lab::new(floor(0., 16.)) else {
        return;
    };
    lab.build(wall(1));
    let mut last = lab.settle(80);
    let (mut worst, mut sum) = (0f32, 0f32);
    let level = mean(&last)[1];
    for _ in 0..20 {
        let now = lab.frame();
        let step = |(a, b): (&[f32; 3], &[f32; 3])| (a[1] - b[1]).abs();
        let jump = last.iter().zip(&now).map(step).sum::<f32>() / now.len() as f32;
        (worst, sum) = (worst.max(jump / level), sum + jump / level);
        last = now;
    }
    eprintln!("平均亮度 {level}，逐帧跳动平均 {}，最大 {worst}", sum / 20.);
    assert!(worst < 0.01, "跳动 {worst}");
}
