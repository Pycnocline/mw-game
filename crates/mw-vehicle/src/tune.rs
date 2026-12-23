//! 手感参数。全部是暂定值，未在真机上长时间试玩。
use mw_physics::DEFAULT_BASE_GRAVITY;

/// 一套物理参数。默认值见各字段。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tune {
    /// 这里没有显式注入重力场时的重力，取 `mw_physics` 的基准值，和掉落物相同，格/秒²。
    ///
    /// 起飞、滑翔与失重由显式升力、浮力、推力与环境重力样本决定，不要靠切换此常量模拟。
    pub gravity: f32,
    /// 空气密度，默认 0.026。比真实大，几格大的翅膀就能飞。
    pub air: f32,
    /// 水的密度，默认 1。
    pub water: f32,
    /// 水里与速度成正比的阻力，默认 0.35。
    pub water_damp: f32,
    /// 每格气室在满温时的升力，默认 5.2。
    pub gas_lift: f32,
    /// 每台发动机的最大推力，默认 186。
    pub engine_push: f32,
    /// 每台电动机供足电时的最大推力，默认 280。
    pub motor_push: f32,
    /// 螺旋桨推力降到零的速度，默认 46。
    pub propeller_speed: f32,
    /// 车轮推力降到零的速度，默认 28。
    pub wheel_speed: f32,
    /// 轮胎抓地系数，默认 1.1。
    pub grip: f32,
    /// 车轮半径，默认 1。大于等于 1 才能滚上一格高的台阶。
    pub wheel_radius: f32,
    /// 悬挂行程，默认 0.6。
    pub travel: f32,
    /// 每台陀螺仪的最大力矩，默认 2860。
    pub gyro: f32,
    /// 速度上限，默认 100。再快会在一步里越过整堵墙。
    pub top_speed: f32,
    /// 转速上限，弧度每秒，默认 20。
    pub top_spin: f32,
    /// 质心低于这个高度的载具会被移除，默认 -4096。
    pub floor: f32,
    /// 撞击后能不能撞碎载具自己的方块，默认能。
    pub break_craft: bool,
    /// 撞击后能不能撞碎地形，默认不能。
    pub break_ground: bool,
}

impl Default for Tune {
    fn default() -> Self {
        Self {
            gravity: DEFAULT_BASE_GRAVITY as f32,
            air: 0.026,
            water: 1.0,
            water_damp: 0.35,
            gas_lift: 5.2,
            engine_push: 186.0,
            motor_push: 280.0,
            propeller_speed: 46.0,
            wheel_speed: 28.0,
            grip: 1.1,
            wheel_radius: 1.0,
            travel: 0.6,
            gyro: 2860.0,
            top_speed: 100.0,
            top_spin: 20.0,
            floor: -4096.0,
            break_craft: true,
            break_ground: false,
        }
    }
}
