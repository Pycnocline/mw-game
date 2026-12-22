//! 使用方块的结果提示。处理者给出提示语键，联机回执只带一个编码，客户端据此翻回键。
//!
//! 表只能在末尾追加：编码是表里的位置加一，已发出的回执和旧客户端按它理解。0 表示没有提示。

/// 选中远程输电站，等着点另一座。
pub const REMOTE_SELECTED: &str = "play.factory.remote.selected";
/// 取消远程站的选择。
pub const REMOTE_CANCELLED: &str = "play.factory.remote.cancelled";
/// 两座远程站已配对。
pub const REMOTE_PAIRED: &str = "play.factory.remote.paired";
/// 一对远程站已拆开。
pub const REMOTE_UNPAIRED: &str = "play.factory.remote.unpaired";
/// 配对没有成功。
pub const REMOTE_FAILED: &str = "play.factory.remote.failed";

/// 限量管每右键一次换一档上限：关、1、4、8、16、32、64（表尾追加，顺序即档位）。
pub const LIMIT_STEPS: [u32; 7] = [0, 1, 4, 8, 16, 32, 64];
/// 限量管各档的提示语键，与 [`LIMIT_STEPS`] 同序。
pub const LIMIT_NOTICES: [&str; 7] = [
    "play.factory.limit.off",
    "play.factory.limit.1",
    "play.factory.limit.4",
    "play.factory.limit.8",
    "play.factory.limit.16",
    "play.factory.limit.32",
    "play.factory.limit.64",
];
/// 传输节点每右键一次多装一个提速件，满了回到 0；各档的提示语键。
pub const KIT_NOTICES: [&str; 4] = [
    "play.factory.node.kits0",
    "play.factory.node.kits1",
    "play.factory.node.kits2",
    "play.factory.node.kits3",
];

/// 线路开关断开。
pub const SWITCH_OPEN: &str = "play.factory.switch.open";
/// 线路开关接通。
pub const SWITCH_CLOSED: &str = "play.factory.switch.closed";

/// 单向阀改为反方向（相对默认朝正轴一侧）。
pub const DIODE_FLIPPED: &str = "play.factory.diode.flipped";
/// 单向阀回到默认方向（朝正轴一侧）。
pub const DIODE_DEFAULT: &str = "play.factory.diode.default";

/// 创造电源每右键一次换一档能级（零至七档），各档的提示语键。
pub const CREATIVE_NOTICES: [&str; 8] = [
    "play.factory.creative.t0",
    "play.factory.creative.t1",
    "play.factory.creative.t2",
    "play.factory.creative.t3",
    "play.factory.creative.t4",
    "play.factory.creative.t5",
    "play.factory.creative.t6",
    "play.factory.creative.t7",
];

/// 优先级调节器每右键一次换一档（默认、一至三档），各档的提示语键。
pub const PRIORITY_NOTICES: [&str; 4] = [
    "play.factory.priority.s0",
    "play.factory.priority.s1",
    "play.factory.priority.s2",
    "play.factory.priority.s3",
];

/// 全部使用提示语键，顺序即编码。
pub const USE_NOTICES: [&str; 32] = [
    REMOTE_SELECTED,
    REMOTE_CANCELLED,
    REMOTE_PAIRED,
    REMOTE_UNPAIRED,
    REMOTE_FAILED,
    LIMIT_NOTICES[0],
    LIMIT_NOTICES[1],
    LIMIT_NOTICES[2],
    LIMIT_NOTICES[3],
    LIMIT_NOTICES[4],
    LIMIT_NOTICES[5],
    LIMIT_NOTICES[6],
    KIT_NOTICES[0],
    KIT_NOTICES[1],
    KIT_NOTICES[2],
    KIT_NOTICES[3],
    SWITCH_OPEN,
    SWITCH_CLOSED,
    CREATIVE_NOTICES[0],
    CREATIVE_NOTICES[1],
    CREATIVE_NOTICES[2],
    CREATIVE_NOTICES[3],
    CREATIVE_NOTICES[4],
    CREATIVE_NOTICES[5],
    CREATIVE_NOTICES[6],
    CREATIVE_NOTICES[7],
    DIODE_FLIPPED,
    DIODE_DEFAULT,
    PRIORITY_NOTICES[0],
    PRIORITY_NOTICES[1],
    PRIORITY_NOTICES[2],
    PRIORITY_NOTICES[3],
];

/// 提示语键对应的回执编码；不在表里为 0。
pub fn use_notice_code(key: &str) -> u64 {
    USE_NOTICES
        .iter()
        .position(|k| *k == key)
        .map_or(0, |i| i as u64 + 1)
}

/// 回执编码对应的提示语键；0 或未知编码为 `None`。
pub fn use_notice_key(code: u64) -> Option<&'static str> {
    let index = usize::try_from(code.checked_sub(1)?).ok()?;
    USE_NOTICES.get(index).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_round_trip_and_zero_means_none() {
        for key in USE_NOTICES {
            assert_eq!(use_notice_key(use_notice_code(key)), Some(key));
        }
        assert_eq!(use_notice_code("play.factory.nothing"), 0);
        assert_eq!(use_notice_key(0), None);
        assert_eq!(use_notice_key(USE_NOTICES.len() as u64 + 1), None);
    }
}
