//! 分层遗迹内容组（world-deep-ruins）：封门与切割工具能级、拆解台按微份返还、
//! 遗迹档案挑选附近 3 个矿床。全程整数，同样输入得到同样结果。

/// 1 份材料折合的微份数（材料篇的份与微份换算）。
pub const MICRO_PER_UNIT: u64 = 120;
/// 遗迹档案一次标出的矿床数。
pub const ARCHIVE_MARKS: usize = 3;
/// 遗迹层数。
pub const LAYERS: u8 = 4;

/// 开启封门失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoorError {
    /// 层号不在 1 至 4 之间。
    BadLayer,
    /// 工具能级不够，携带所需的最低能级。
    NeedLevel(u8),
}

impl DoorError {
    /// 给玩家看的提示，例如“需要能级 2 的切割工具”。
    pub fn message(&self) -> String {
        match self {
            Self::BadLayer => "没有这一层".to_owned(),
            Self::NeedLevel(n) => format!("需要能级 {n} 的切割工具"),
        }
    }
}

/// 进入某层所需的切割工具最低能级：第 1 层没有封门，第 2、3、4 层需要能级 1、2、3。
pub const fn door_level(layer: u8) -> Option<u8> {
    match layer {
        1 => Some(0),
        2..=4 => Some(layer - 1),
        _ => None,
    }
}

/// 持有能级 `tool_level` 的切割工具（0 表示没有）能否进入第 `layer` 层。
pub fn open_layer(tool_level: u8, layer: u8) -> Result<(), DoorError> {
    match door_level(layer) {
        None => Err(DoorError::BadLayer),
        Some(need) if tool_level >= need => Ok(()),
        Some(need) => Err(DoorError::NeedLevel(need)),
    }
}

/// 该能级最深能进入的层号（上限 4）。
pub fn deepest_layer(tool_level: u8) -> u8 {
    tool_level.saturating_add(1).min(LAYERS)
}

/// 切割工具标识对应的能级，非切割工具返回 `None`。
pub fn cut_tool_level(id: &str) -> Option<u8> {
    match id {
        "base:cut_tool_t1" => Some(1),
        "base:cut_tool_t2" => Some(2),
        "base:cut_tool_t3" => Some(3),
        _ => None,
    }
}

/// 拆解台：`count` 个残存设备拆成材料，返还其配方材料的一半，按微份计。
/// `recipe` 是单个设备的材料与微份数；先累计总量再取半，不对每个设备单独取整。
/// 材料顺序与配方一致，数量为 0 的材料不返还。
pub fn dismantle(recipe: &[(&str, u64)], count: u32) -> Vec<(String, u64)> {
    recipe
        .iter()
        .map(|&(item, micro)| (item.to_owned(), micro.saturating_mul(u64::from(count)) / 2))
        .filter(|(_, micro)| *micro > 0)
        .collect()
}

/// 档案可标出的矿床：方块坐标与主矿标识。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchiveDeposit {
    /// 矿床位置。
    pub pos: [i64; 3],
    /// 主矿标识。
    pub main: String,
}

fn dist2(a: [i64; 3], b: [i64; 3]) -> u128 {
    let (dx, dz) = (
        u128::from(a[0].abs_diff(b[0])),
        u128::from(a[2].abs_diff(b[2])),
    );
    dx * dx + dz * dz
}

/// 遗迹档案：在候选矿床里取距 `at` 水平距离最近的 3 个，相同距离按坐标升序。
/// 调用方把返回的位置和主矿记入勘测图层（知识等级 1）。
pub fn archive_targets(at: [i64; 3], deposits: &[ArchiveDeposit]) -> Vec<ArchiveDeposit> {
    let mut all: Vec<_> = deposits.iter().collect();
    all.sort_by_key(|d| (dist2(at, d.pos), d.pos));
    all.dedup_by_key(|d| d.pos);
    all.into_iter().take(ARCHIVE_MARKS).cloned().collect()
}
