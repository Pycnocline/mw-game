//! 信息时代压板线的造价（待平衡，暂定值）：整条线值几台四档压板机，再按件分摊。
//! 一条线顶几台机器的产量另在 [`mw_machine::press_line::LINE_RUNS`]。

use super::assembled_cost;

/// 满配线（三台机架）的总料约等于几台四档机器。产量顶 64 台，所以用料大约省三分之一。
pub const LINE_COST_MACHINES: u32 = 40;
/// 主机架和每台加装机架各占总料的百分之几。
pub const STAND_PERCENT: u32 = 20;
/// 加热炉占百分之几。
pub const FURNACE_PERCENT: u32 = 18;
/// 冷却段占百分之几。
pub const COOLING_PERCENT: u32 = 6;
/// 卷取机占百分之几。
pub const COILER_PERCENT: u32 = 16;
/// 一个五档机壳折几块钛板：覆钛一次用 1000 毫升钛液，铸一块板用 100 毫升。
pub const CASING_PLATES: u32 = 10;

/// 占总料 `percent`% 的一件要几个五档机壳、几块钛板、几个钛齿轮、几块五档控制板。
///
/// 约一半的板折成机壳：装配机每种料最多收 64 件，全用散板时一台机架就放不下。
pub const fn press_line_part(percent: u32) -> [(&'static str, u32); 4] {
    let one = assembled_cost(4);
    let plates = (one.plates * LINE_COST_MACHINES * percent).div_ceil(100);
    let casings = plates / (2 * CASING_PLATES);
    [
        ("casing_t5", casings),
        ("plate_titanium", plates - casings * CASING_PLATES),
        (
            "gear_titanium",
            (one.gears * LINE_COST_MACHINES * percent).div_ceil(100),
        ),
        (
            "control_board_t5",
            (one.circuits * LINE_COST_MACHINES * percent).div_ceil(100),
        ),
    ]
}
