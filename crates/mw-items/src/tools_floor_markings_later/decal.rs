//! 贴花图案、标识互转与按邻接选形状。

/// 贴花图案，共 30 种。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Decal {
    /// 直线。
    Line,
    /// 转角。
    Corner,
    /// 箭头。
    Arrow,
    /// 斜纹。
    Hatch,
    /// 数字 0 至 9，参数为数字。
    Digit(u8),
    /// 虚线。
    Dashed,
    /// 双线。
    Double,
    /// 警示条。
    Hazard,
    /// 警告符号。
    SymWarning,
    /// 电力符号。
    SymPower,
    /// 流体符号。
    SymFluid,
    /// 出口符号。
    SymExit,
    /// 十字路口。
    Cross4,
    /// 丁字路口。
    Tee,
    /// 尽头。
    End,
    /// 边线。
    Edge,
    /// 方框。
    Square,
    /// 车道。
    Lane,
    /// 条纹。
    Stripes,
    /// 禁入符号。
    SymNoEntry,
    /// 禁踏符号。
    SymNoStep,
}

const KEYS: [(&str, Decal); 20] = [
    ("line", Decal::Line),
    ("corner", Decal::Corner),
    ("arrow", Decal::Arrow),
    ("hatch", Decal::Hatch),
    ("dashed", Decal::Dashed),
    ("double", Decal::Double),
    ("hazard", Decal::Hazard),
    ("symbol_warning", Decal::SymWarning),
    ("symbol_power", Decal::SymPower),
    ("symbol_fluid", Decal::SymFluid),
    ("symbol_exit", Decal::SymExit),
    ("cross4", Decal::Cross4),
    ("tee", Decal::Tee),
    ("end", Decal::End),
    ("edge", Decal::Edge),
    ("square", Decal::Square),
    ("lane", Decal::Lane),
    ("stripes", Decal::Stripes),
    ("symbol_no_entry", Decal::SymNoEntry),
    ("symbol_no_step", Decal::SymNoStep),
];

impl Decal {
    /// 全部 30 种贴花：数字 0 至 9 加其余 20 种。
    pub fn all() -> Vec<Decal> {
        let mut v: Vec<Decal> = (0..10).map(Decal::Digit).collect();
        v.extend(KEYS.iter().map(|(_, d)| *d));
        v
    }

    /// 登记册标识，如 `base:decal_line`、`base:decal_digit_3`。
    pub fn key(self) -> String {
        match self {
            Decal::Digit(n) => format!("base:decal_digit_{n}"),
            d => {
                let name = KEYS.iter().find(|(_, k)| *k == d).map(|(n, _)| *n);
                format!("base:decal_{}", name.unwrap_or("line"))
            }
        }
    }

    /// 由标识反查贴花，数字只接受 0 至 9。
    pub fn from_key(key: &str) -> Option<Decal> {
        let rest = key.strip_prefix("base:decal_")?;
        if let Some(d) = rest.strip_prefix("digit_") {
            return d.parse::<u8>().ok().filter(|n| *n < 10).map(Decal::Digit);
        }
        KEYS.iter().find(|(n, _)| *n == rest).map(|(_, d)| *d)
    }

    /// 是否属于可随邻居自动换形的线型（直线、转角、丁字、十字、尽头）。
    pub fn is_route(self) -> bool {
        matches!(
            self,
            Decal::Line | Decal::Corner | Decal::Tee | Decal::Cross4 | Decal::End
        )
    }
}

/// 按四邻接掩码（位 0 至 3 依次为北、东、南、西，有连接为 1）选形状与旋转。
///
/// 无连接或一个连接得到尽头，对穿得到直线，相邻两个得到转角，三个得到丁字，四个得到十字路口。
pub fn shape_for(mask: u8) -> (Decal, u8) {
    let m = mask & 0b1111;
    let has = |d: u8| m & (1 << (d % 4)) != 0;
    match m.count_ones() {
        0 => (Decal::Line, 0),
        1 => (Decal::End, m.trailing_zeros() as u8),
        2 if m == 0b0101 => (Decal::Line, 0),
        2 if m == 0b1010 => (Decal::Line, 1),
        2 => (
            (Decal::Corner),
            (0..4).find(|d| has(*d) && has(d + 1)).unwrap_or(0),
        ),
        3 => (Decal::Tee, (0..4).find(|d| !has(*d)).unwrap_or(0)),
        _ => (Decal::Cross4, 0),
    }
}
