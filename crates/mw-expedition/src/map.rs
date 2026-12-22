//! 固定地图：方块名与坐标。地面在超平坦地表 [`GROUND`]，建筑从它上面一层起。
//!
//! 出生点在原点，也就是安全站门内。一条路沿 x 轴通到东边的泵站；中间有一道
//! 南北向的隔墙，路面穿墙处是积水的检修道和水闸。排水前只能从墙的两端绕行。

/// 地面高度。
pub const GROUND: i32 = 64;

/// 方块名：安全站登记台（收货口）。
pub const DEPOT: &str = "base:exp_depot";
/// 方块名：泵站控制台。
pub const PUMP: &str = "base:exp_pump";
/// 方块名：维修间物资柜。
pub const LOCKER: &str = "base:exp_locker";
/// 方块名：熄灭的路灯。
pub const LAMP_OFF: &str = "base:exp_lamp_off";
/// 方块名：亮着的路灯。
pub const LAMP_ON: &str = "base:exp_lamp_on";
/// 方块名：水闸栅。
pub const SLUICE: &str = "base:exp_sluice";

/// 登记台位置。
pub const DEPOT_AT: [i32; 3] = [-3, GROUND + 1, -6];
/// 物资柜位置。
pub const LOCKER_AT: [i32; 3] = [9, GROUND + 1, -6];
/// 泵站控制台位置。
pub const PUMP_AT: [i32; 3] = [33, GROUND + 1, -6];

/// 路灯灯头。复电后由登记台点亮；泵站控制台看东边第一盏判断有没有电。
pub const LAMPS: [[i32; 3]; 4] = [
    [4, GROUND + 3, 3],
    [12, GROUND + 3, 3],
    [28, GROUND + 3, 3],
    [36, GROUND + 3, 3],
];

/// 泵站判断供电看的那盏灯。
pub const POWER_PROBE: [i32; 3] = LAMPS[2];

/// 隔墙所在的 x。
pub const WALL_X: i32 = 20;
/// 隔墙向南北各延伸的格数。
pub const WALL_HALF: i32 = 20;

/// 排水后要清掉的格子：检修道里的水，以及水闸栅。
pub fn passage() -> Vec<([i32; 3], &'static str)> {
    let mut out = Vec::new();
    for z in -1..=1 {
        for x in WALL_X - 1..=WALL_X + 1 {
            out.push(([x, GROUND, z], "base:water"));
        }
        for y in [GROUND + 1, GROUND + 2] {
            out.push(([WALL_X, y, z], SLUICE));
        }
    }
    out
}

/// `target` 相对 `from` 的偏移，站点的世界请求用。
pub fn offset(from: [i32; 3], target: [i32; 3]) -> [i32; 3] {
    [0, 1, 2].map(|i| target[i] - from[i])
}
