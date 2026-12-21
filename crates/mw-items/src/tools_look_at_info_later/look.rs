//! 准星信息：挖掘需求、设备状态、成长进度、所有者与锁。

/// 挖掘需求的判定结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HarvestCheck {
    /// 手持工具类别与档位都够。
    Qualified,
    /// 空手或手持的不是工具。
    NoTool,
    /// 工具类别不对。
    WrongClass,
    /// 类别对但档位不足。
    TierTooLow {
        /// 需要的档位。
        need: u8,
        /// 手持工具的档位。
        have: u8,
    },
}

/// 准星对准方块时，判断手持是否合格。`held` 为（工具类别，档位）；
/// 档位大于等于需求即合格。
pub fn harvest_check(need_class: &str, need_tier: u8, held: Option<(&str, u8)>) -> HarvestCheck {
    match held {
        None => HarvestCheck::NoTool,
        Some((class, _)) if class != need_class => HarvestCheck::WrongClass,
        Some((_, tier)) if tier < need_tier => HarvestCheck::TierTooLow {
            need: need_tier,
            have: tier,
        },
        Some(_) => HarvestCheck::Qualified,
    }
}

/// 设备面的用途。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaceIo {
    /// 输入面。
    Input,
    /// 输出面。
    Output,
}

/// 设备当前状态，由调用方从设备读出。
#[derive(Clone, Debug, Default)]
pub struct MachineState {
    /// 当前进度（刻）。
    pub progress: u32,
    /// 一轮总耗时（刻）；0 表示没在加工。
    pub total: u32,
    /// 当前储能。
    pub energy: u32,
    /// 储能上限。
    pub energy_cap: u32,
    /// 各面的用途，下标为面编号。
    pub faces: Vec<FaceIo>,
    /// 配方输入：（物品标识，已有件数，需要件数）。
    pub inputs: Vec<(String, u32, u32)>,
}

/// 准星上的设备状态行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MachineLine {
    /// 进度，千分数；没在加工为 0。
    pub progress_per_mille: u32,
    /// 能量，千分数；上限为 0 时为 0。
    pub energy_per_mille: u32,
    /// 缺的原料：（物品标识，还缺件数），按输入顺序。
    pub missing: Vec<(String, u32)>,
    /// 输入面与输出面的面编号。
    pub input_faces: Vec<usize>,
    /// 输出面的面编号。
    pub output_faces: Vec<usize>,
}

/// 生成设备状态行；缺原料时列出缺什么、缺多少。
pub fn machine_line(s: &MachineState) -> MachineLine {
    let per = |a: u32, b: u32| {
        if b == 0 {
            0
        } else {
            (u64::from(a.min(b)) * 1000 / u64::from(b)) as u32
        }
    };
    let faces = |want: FaceIo| {
        (0..s.faces.len())
            .filter(|&i| s.faces[i] == want)
            .collect::<Vec<_>>()
    };
    MachineLine {
        progress_per_mille: per(s.progress, s.total),
        energy_per_mille: per(s.energy, s.energy_cap),
        missing: s
            .inputs
            .iter()
            .filter(|(_, have, need)| have < need)
            .map(|(k, have, need)| (k.clone(), need - have))
            .collect(),
        input_faces: faces(FaceIo::Input),
        output_faces: faces(FaceIo::Output),
    }
}

/// 植物成长显示。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GrowthView {
    /// 当前阶段，从 0 数起。
    pub stage: u32,
    /// 阶段总数。
    pub stages: u32,
    /// 到成熟还剩的刻数。
    pub remaining_ticks: u64,
    /// 是否已成熟（末阶段）。
    pub mature: bool,
}

/// 成长进度：每个阶段 `ticks_per_stage` 刻，`into_stage` 为本阶段已过的刻数；
/// 末阶段（`stages - 1`）即成熟，剩余 0。`stages` 或 `ticks_per_stage` 为 0 时按已成熟处理。
pub fn growth_view(stage: u32, stages: u32, ticks_per_stage: u32, into_stage: u32) -> GrowthView {
    let last = stages.saturating_sub(1);
    let stage = stage.min(last);
    let mature = stage >= last;
    let remaining = if mature {
        0
    } else {
        let left_stages = u64::from(last - stage);
        let total = left_stages * u64::from(ticks_per_stage);
        total.saturating_sub(u64::from(into_stage.min(ticks_per_stage)))
    };
    GrowthView {
        stage,
        stages,
        remaining_ticks: remaining,
        mature,
    }
}

/// 对容器或门，查看者拥有的权限。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// 无主：任何人可用。
    Free,
    /// 查看者就是所有者。
    Owner,
    /// 已被所有者授权的成员。
    Member,
    /// 未上锁时的其他人：可使用，不可管理。
    Guest,
    /// 已上锁且不是所有者或成员。
    Denied,
}

/// 准星上的所有者与锁信息。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnerLine {
    /// 所有者名；无主为 `None`。
    pub owner: Option<String>,
    /// 是否上锁。
    pub locked: bool,
    /// 查看者的可用权限。
    pub access: Access,
}

/// 生成所有者与锁信息：无主则谁都可用；所有者与成员总能用；
/// 其余人未上锁为访客，上锁则拒绝。
pub fn owner_line(owner: Option<&str>, locked: bool, viewer: &str, members: &[&str]) -> OwnerLine {
    let access = match owner {
        None => Access::Free,
        Some(o) if o == viewer => Access::Owner,
        Some(_) if members.contains(&viewer) => Access::Member,
        Some(_) if locked => Access::Denied,
        Some(_) => Access::Guest,
    };
    OwnerLine {
        owner: owner.map(str::to_owned),
        locked,
        access,
    }
}
