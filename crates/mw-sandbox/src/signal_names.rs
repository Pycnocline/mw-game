//! 信号电路方块名到物品名的换算。

/// 信号元件换了设置也还是同一种物品。
const SIGNAL_MODES: [(&str, &str); 13] = [
    ("indicator_lamp_yellow", "indicator_lamp"),
    ("indicator_lamp_red", "indicator_lamp"),
    ("daylight_sensor_inverted", "daylight_sensor"),
    ("clock_block_2", "clock_block"),
    ("clock_block_5", "clock_block"),
    ("clock_block_10", "clock_block"),
    ("clock_block_30", "clock_block"),
    ("clock_block_60", "clock_block"),
    ("signal_delay_2", "signal_delay"),
    ("signal_delay_4", "signal_delay"),
    ("signal_delay_8", "signal_delay"),
    ("signal_gate_xor", "signal_gate"),
    ("signal_compare_subtract", "signal_compare"),
];

/// 去掉信号电路方块名里的朝向、外观和设置，得到物品名。
pub(crate) fn signal_item(name: &str) -> Option<&str> {
    let name = name.split(':').next()?;
    let name = name
        .strip_suffix("_on")
        .or_else(|| name.strip_suffix("_busy"))
        .unwrap_or(name);
    let mode = SIGNAL_MODES.iter().find(|(mode, _)| *mode == name);
    Some(mode.map_or(name, |(_, item)| item))
}
