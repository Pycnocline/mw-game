//! 光照、夜晚与营地：亮度常量、游荡者生成、营火、指示灯、夜晚亮度选项、夜视镜片与矿灯。

use super::{dist2, Pos};

/// 荧光块亮度；不需供电，也不能给设备供电。
pub const GLOW_BRIGHTNESS: u32 = 10;
/// 指示灯亮度。
pub const LAMP_BRIGHTNESS: u32 = 5;
/// 营火亮度。
pub const CAMPFIRE_BRIGHTNESS: u32 = 12;
/// 一份木柴在营火里烧多久（游戏毫秒）：8 分钟。
pub const CAMPFIRE_BURN_MS: u32 = 8 * 60 * 1000;
/// 营火半径内不生成敌对生物，单位格。
pub const CAMPFIRE_NO_SPAWN_RADIUS: u32 = 8;
/// 游荡者生成所需的最大亮度。
pub const WANDERER_MAX_LIGHT: u32 = 3;
/// 矿灯头饰在身周制造的亮度。
pub const HEADLAMP_LIGHT: u32 = 8;
/// 夜视头饰与夜视镜片保证的最低画面亮度。
pub const NIGHT_VISION_MIN: u32 = 8;
/// 标准夜晚的户外亮度下限。
pub const STANDARD_NIGHT_OUTDOOR_MIN: u32 = 4;
/// 标准夜晚的洞穴亮度下限。
pub const STANDARD_NIGHT_CAVE_MIN: u32 = 2;

/// 设备状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// 正常。
    Normal,
    /// 告警。
    Warning,
    /// 故障。
    Fault,
}

/// 指示灯的三种颜色。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LampColor {
    /// 绿。
    Green,
    /// 黄。
    Yellow,
    /// 红。
    Red,
}

/// 指示灯跟随邻接信号或设备状态：正常绿、告警黄、故障红。
pub fn lamp_color(status: Status) -> LampColor {
    match status {
        Status::Normal => LampColor::Green,
        Status::Warning => LampColor::Yellow,
        Status::Fault => LampColor::Red,
    }
}

/// 点燃的营火是否让 `at` 处不再生成敌对生物（半径含边界，球形）。
pub fn campfire_protects(fire: Pos, at: Pos) -> bool {
    let r = u64::from(CAMPFIRE_NO_SPAWN_RADIUS);
    dist2(fire, at) <= r * r
}

/// 游荡者生成：夜晚、地表、方块亮度不超过 3，且不在任何营火保护范围内。
/// 夜视镜片只改画面，不参与这里的亮度。
pub fn wanderer_spawns(light: u32, night: bool, surface: bool, fires: &[Pos], at: Pos) -> bool {
    night
        && surface
        && light <= WANDERER_MAX_LIGHT
        && !fires.iter().any(|&f| campfire_protects(f, at))
}

/// 准星亮度提示显示的内容。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LightReadout {
    /// 此处亮度。
    pub brightness: u32,
    /// 此处夜晚是否会生成敌对生物。
    pub hostile_spawn: bool,
}

/// 亮度提示：显示此处亮度，以及夜晚是否会生成敌对生物（按游荡者规则）。
pub fn light_readout(light: u32, surface: bool, fires: &[Pos], at: Pos) -> LightReadout {
    LightReadout {
        brightness: light,
        hostile_spawn: wanderer_spawns(light, true, surface, fires, at),
    }
}

/// 夜晚亮度选项，由亮到暗。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Darkness {
    /// 标准。
    Standard,
    /// 昏暗。
    Dim,
    /// 漆黑。
    Dark,
}

/// 选项只能调低亮度：换到同档或更暗的选项才允许。
pub fn can_change_darkness(from: Darkness, to: Darkness) -> bool {
    to >= from
}

/// 标准夜晚的亮度下限：户外 4、洞穴 2。昏暗与漆黑的下限未给，返回 `None`。
pub fn night_floor(option: Darkness, cave: bool) -> Option<u32> {
    match (option, cave) {
        (Darkness::Standard, false) => Some(STANDARD_NIGHT_OUTDOOR_MIN),
        (Darkness::Standard, true) => Some(STANDARD_NIGHT_CAVE_MIN),
        _ => None,
    }
}

/// 护甲部位。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArmorSlot {
    /// 头盔。
    Helmet,
    /// 胸甲。
    Chest,
    /// 护腿。
    Legs,
    /// 靴子。
    Boots,
}

/// 夜视镜片只能装在头盔上。
pub fn lens_fits(slot: ArmorSlot) -> bool {
    slot == ArmorSlot::Helmet
}

/// 画面亮度：装有夜视镜片（或夜视头饰）时至少 8，不会调低；不改变生物生成。
pub fn screen_brightness(base: u32, night_vision: bool) -> u32 {
    if night_vision {
        base.max(NIGHT_VISION_MIN)
    } else {
        base
    }
}

/// 矿灯头饰与夜视头饰同占头饰槽，只能二选一。
pub fn head_choice_valid(headlamp: bool, night_visor: bool) -> bool {
    !(headlamp && night_visor)
}
