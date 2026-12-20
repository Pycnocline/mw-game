//! 工业核心材料 1/9：压板机、粉碎机、车床、拉丝机、成型机与装配机的加工规则。
//!
//! 份额单位为四分之一份（`quarters`）：粉、锭、板各 4，杆与线各 2，碎粉 1，
//! 齿轮 12（3 份），管 8（2 份）。除粉碎机按份额拆分外，所有加工无损。
//! 全部为整数运算，与游戏时间无关，同样输入得到同样结果。

/// 材料的加工形态。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Form {
    /// 粉，1 份。
    Powder,
    /// 碎粉，1/4 份。
    Fines,
    /// 锭（晶体称晶块），1 份。
    Ingot,
    /// 板（晶体称切片），1 份。
    Plate,
    /// 杆，1/2 份。
    Rod,
    /// 线，1/2 份。
    Wire,
    /// 齿轮，3 份。
    Gear,
    /// 管，2 份。
    Tube,
}

impl Form {
    /// 一件该形态含有的四分之一份数。
    pub const fn quarters(self) -> u32 {
        match self {
            Form::Fines => 1,
            Form::Rod | Form::Wire => 2,
            Form::Powder | Form::Ingot | Form::Plate => 4,
            Form::Tube => 8,
            Form::Gear => 12,
        }
    }
}

/// 加工站种类；每种有若干档位，登记 id 随档位变化。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Station {
    /// 压板机：锭压成板。
    Press,
    /// 粉碎机：任一形态粉碎成粉与碎粉。
    Crusher,
    /// 车床：锭车成杆。
    Lathe,
    /// 拉丝机：杆拉成线。
    WireDrawer,
    /// 成型机：锭成齿轮或管。
    Former,
    /// 装配机：装配设备与组件，数值未定。
    Assembler,
}

/// 一次加工的结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    /// 产出的形态与件数。
    pub outputs: Vec<(Form, u32)>,
    /// 实际消耗的输入件数。
    pub used: u32,
    /// 凑不满一批而留下的输入件数。
    pub left: u32,
}

impl Station {
    /// 全部加工站。
    pub const ALL: [Station; 6] = [
        Station::Press,
        Station::Crusher,
        Station::Lathe,
        Station::WireDrawer,
        Station::Former,
        Station::Assembler,
    ];

    /// 登记 id 中的基础名。
    pub const fn name(self) -> &'static str {
        match self {
            Station::Press => "press",
            Station::Crusher => "crusher",
            Station::Lathe => "lathe",
            Station::WireDrawer => "wire_drawer",
            Station::Former => "former",
            Station::Assembler => "assembler",
        }
    }

    /// 最高档位：装配机 7，其余 5。
    pub const fn max_tier(self) -> u8 {
        match self {
            Station::Assembler => 7,
            _ => 5,
        }
    }

    /// 一档登记 id 是否不带 `_t1` 后缀（压板机、粉碎机、装配机）。
    const fn bare_t1(self) -> bool {
        matches!(self, Station::Press | Station::Crusher | Station::Assembler)
    }

    /// 指定档位的方块 id；档位越界返回 `None`。
    pub fn id(self, tier: u8) -> Option<String> {
        if tier == 0 || tier > self.max_tier() {
            return None;
        }
        Some(if tier == 1 && self.bare_t1() {
            format!("base:{}", self.name())
        } else {
            format!("base:{}_t{tier}", self.name())
        })
    }

    /// 由方块 id 反查加工站与档位。
    pub fn parse(id: &str) -> Option<(Station, u8)> {
        Station::ALL.into_iter().find_map(|s| {
            (1..=s.max_tier()).find_map(|t| (s.id(t).as_deref() == Some(id)).then_some((s, t)))
        })
    }

    /// 用 `count` 件 `input` 加工出 `want`；不支持的组合或不足一批返回 `None`。
    pub fn run(self, input: Form, count: u32, want: Form) -> Option<Run> {
        use Form::*;
        let (per, out) = match (self, input, want) {
            (Station::Press, Ingot, Plate) => (1, (Plate, 1)),
            (Station::Lathe, Ingot, Rod) => (1, (Rod, 2)),
            (Station::WireDrawer, Rod, Wire) => (1, (Wire, 1)),
            (Station::Former, Ingot, Gear) => (3, (Gear, 1)),
            (Station::Former, Ingot, Tube) => (2, (Tube, 1)),
            (Station::Crusher, f, Powder) if f != Powder => return crush(f, count),
            _ => return None,
        };
        let batches = count / per;
        let used = batches * per;
        if batches == 0 {
            return None;
        }
        Some(Run {
            outputs: vec![(out.0, batches.checked_mul(out.1)?)],
            used,
            left: count - used,
        })
    }
}

/// 粉碎：总份额按 4 取整为粉，余数为碎粉，不丢份额。
fn crush(input: Form, count: u32) -> Option<Run> {
    let total = u64::from(input.quarters()) * u64::from(count);
    let powder = u32::try_from(total / 4).ok()?;
    let fines = u32::try_from(total % 4).ok()?;
    let mut outputs = Vec::new();
    if powder > 0 {
        outputs.push((Form::Powder, powder));
    }
    if fines > 0 {
        outputs.push((Form::Fines, fines));
    }
    (!outputs.is_empty()).then_some(Run {
        outputs,
        used: count,
        left: 0,
    })
}
