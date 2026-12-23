//! 开关灯以后弹来的光要很快跟上，不能像墙自己在发光。

use crate::lab::{floor, mean, Lab};

/// 封顶的白屋子，远墙前挂一盏灯，光级一格降一级。
fn room(on: bool) -> impl Fn(usize, usize, usize) -> (u16, u8, u8) {
    move |x, y, z| {
        let shell = [0, 7].contains(&y) || [1, 14].contains(&x) || [1, 14].contains(&z);
        let away = x.abs_diff(8) + y.abs_diff(4) + z.abs_diff(12);
        let lamp = if on { 14usize.saturating_sub(away) } else { 0 };
        (u16::from(shell), 0, if shell { 0 } else { lamp as u8 })
    }
}

#[test]
fn bounced_lamp_light_follows_the_switch() {
    let Some(mut lab) = Lab::new(floor(2., 14.)) else {
        return;
    };
    let red = |light: &[[f32; 3]]| mean(light)[0];
    lab.build_lit(room(true));
    let full = red(&lab.settle(80));
    assert!(full > 0.01, "灯光没有弹过来：{full}");

    lab.build_lit(room(false));
    let off = (1..200).find(|_| red(&lab.frame()) < full * 0.1);
    lab.settle(80);
    lab.build_lit(room(true));
    let on = (1..200).find(|_| red(&lab.frame()) > full * 0.9);
    eprintln!("亮度 {full}，关灯 {off:?} 帧降到一成，开灯 {on:?} 帧升到九成");
    // 每秒 24 帧的录像里也只有约三分之一秒。
    assert!(off.is_some_and(|n| n <= 8), "关灯 {off:?}");
    assert!(on.is_some_and(|n| n <= 8), "开灯 {on:?}");
}
