//! 看全局光照用的三处小景，由 [`super::mirror`] 按 `MW_MIRROR` 搭在景观机位四周。
//! 坐标是向前、向右、离地几格；镜头在原点朝前看。

/// 开了窗的房间：白墙白顶、木地板，右墙开两扇窗，靠窗铺红地毯，左前角立一块绿布。
pub fn window(f: i32, s: i32, y: i32) -> &'static str {
    let walls = f == -5 || f == 7 || s.abs() == 5;
    if f < -5 || s.abs() > 5 || y > 5 {
        return "base:air";
    }
    match (f, s, y) {
        (1..=2 | 4..=5, 5, 1..=3) => "base:air",
        (_, _, -1) if !walls && (1..=5).contains(&f) && (0..=3).contains(&s) => "base:cloth_red",
        (_, _, -1) => "base:planks",
        (_, _, 5) => "base:cloth_white",
        (6, -4..=-3, 0..=3) => "base:cloth_green",
        _ if walls => "base:cloth_white",
        _ => "base:air",
    }
}

/// 山洞：镜头在洞里朝洞口看，中段拐出一个小侧室。
pub fn cave(f: i32, s: i32, y: i32) -> &'static str {
    let wobble = (f * 5 + 3).rem_euclid(3) - 1;
    let tunnel = (s - wobble / 2).abs() <= 2 && (0..=3).contains(&y);
    let side = (5..=9).contains(&f) && (-7..=-2).contains(&s) && (0..=2).contains(&y);
    match f {
        16.. if y >= 0 => "base:air",
        16.. => "base:grass",
        _ if f > -8 && (tunnel || side) => "base:air",
        _ => "base:stone",
    }
}

/// 露天院子：白地面，左边红墙右边绿墙，正前方白墙，中间一根白柱子。
pub fn colors(f: i32, s: i32, y: i32) -> &'static str {
    match (f, s, y) {
        (_, _, -1) => "base:cloth_white",
        (0..=7, -4, 0..=3) => "base:cloth_red",
        (0..=7, 4, 0..=3) => "base:cloth_green",
        (7, -4..=4, 0..=3) => "base:cloth_white",
        (4, 0, 0..=2) => "base:cloth_white",
        _ => "base:air",
    }
}
