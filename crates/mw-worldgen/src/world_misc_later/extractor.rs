//! 萃取塔筛选板与状态面板、首次远程萃取奖杯。

/// 筛选模式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// 白名单：只产名单里的矿种。
    Whitelist,
    /// 黑名单：名单里的矿种不产。
    Blacklist,
}

/// 按筛选板得到实际参与序列的矿种，保持原有顺序；被排除的矿种不占序列位置。
pub fn filtered_sequence(all: &[&str], list: &[&str], mode: Mode) -> Vec<String> {
    all.iter()
        .filter(|k| list.contains(k) == matches!(mode, Mode::Whitelist))
        .map(|k| (*k).to_owned())
        .collect()
}

/// 状态面板上一类矿床的一行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    /// 已计入：成分权重。
    Counted {
        /// 矿种。
        kind: String,
        /// 权重。
        weight: u32,
    },
    /// 未计入：提示缺少的勘测等级。
    Missing {
        /// 矿种。
        kind: String,
        /// 还需要的知识等级。
        need_level: u8,
    },
}

/// 生成状态面板：玩家图层里的等级达到 `required` 的矿种计入，否则提示缺什么等级。
pub fn status(kinds: &[(&str, u32, u8)], required: u8) -> Vec<Row> {
    kinds
        .iter()
        .map(|&(k, w, lvl)| {
            if lvl >= required {
                Row::Counted {
                    kind: k.to_owned(),
                    weight: w,
                }
            } else {
                Row::Missing {
                    kind: k.to_owned(),
                    need_level: required,
                }
            }
        })
        .collect()
}

/// 首次远程萃取奖杯：完成一次产出并入库。
pub const fn first_extractor_trophy(produced: bool, stored: bool) -> bool {
    produced && stored
}
