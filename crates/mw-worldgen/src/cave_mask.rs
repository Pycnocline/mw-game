//! 单区块 4096 B 共享 8-bit 洞穴掩码与原型覆盖优先级契约。
//!
//! [`CaveMask`] 仅存活于单区块生成栈内，不跨线程共享、不落盘。

/// 洞穴原型类别（占用 [`CaveMask`] 低 4 位 `0..=13`）。
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaveKind {
    /// 未雕刻实心岩体。
    Solid = 0,
    /// 次级隧道。
    MinorTunnel = 1,
    /// 主廊道边缘。
    SpineEdge = 2,
    /// A1 竖井天坑。
    A1Sinkhole = 3,
    /// A2 钙华阶梯厅。
    A2Travertine = 4,
    /// A3 崩塌穹顶。
    A3CollapseDome = 5,
    /// A4 断层裂谷。
    A4FaultRift = 6,
    /// A5 菌穹大厅。
    A5FungalVault = 7,
    /// A6 玄武岩熔岩管。
    A6BasaltTube = 8,
    /// A7 承压含水层。
    A7Aquifer = 9,
    /// A8 晶洞。
    A8Geode = 10,
    /// A8 岩盐溶腔。
    A8Halite = 11,
    /// A9 地热裂隙室。
    A9Geothermal = 12,
    /// 地表-地下耦合入口切口。
    PortalCut = 13,
}

impl CaveKind {
    /// 从掩码低 4 位还原原型类别，未定义值 `14..=15` 安全回退为 [`Self::Solid`]。
    pub const fn from_u8(v: u8) -> Self {
        match v & CaveMask::KIND_MASK {
            1 => Self::MinorTunnel,
            2 => Self::SpineEdge,
            3 => Self::A1Sinkhole,
            4 => Self::A2Travertine,
            5 => Self::A3CollapseDome,
            6 => Self::A4FaultRift,
            7 => Self::A5FungalVault,
            8 => Self::A6BasaltTube,
            9 => Self::A7Aquifer,
            10 => Self::A8Geode,
            11 => Self::A8Halite,
            12 => Self::A9Geothermal,
            13 => Self::PortalCut,
            _ => Self::Solid,
        }
    }

    /// 返回原型重叠优先级（数值越大优先级越高）。
    pub const fn priority(self) -> u8 {
        match self {
            Self::Solid => 0,
            Self::MinorTunnel => 1,
            Self::SpineEdge => 2,
            Self::A2Travertine => 3,
            Self::A3CollapseDome | Self::A5FungalVault => 4,
            Self::A4FaultRift => 5,
            Self::A6BasaltTube => 6,
            Self::A8Geode | Self::A8Halite | Self::A9Geothermal => 7,
            Self::A7Aquifer => 8,
            Self::A1Sinkhole | Self::PortalCut => 9,
        }
    }
}

/// 索引 `((y & 15) << 8) | ((z & 15) << 4) | (x & 15)`，精确占用 4096 B。
///
/// 位布局：`0..=3` 为 [`CaveKind`]，`4` 含水，`5` 熔岩，`6` 封壳禁挖，`7` 保护禁覆。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaveMask {
    /// 4096 个单字节格位。
    pub cells: [u8; 4096],
}

impl Default for CaveMask {
    fn default() -> Self {
        Self::empty()
    }
}

impl CaveMask {
    /// 低 4 位原型掩码。
    pub const KIND_MASK: u8 = 0x0F;
    /// 含水体/暗河/钙华池占据标记。
    pub const FLAG_FLOODED: u8 = 0x10;
    /// 局域熔岩槽/熔岩核占据标记。
    pub const FLAG_LAVA: u8 = 0x20;
    /// 承压水封壳/晶洞外壳/硬化岩领标记（禁后续挖穿）。
    pub const FLAG_LINED: u8 = 0x40;
    /// 石桥/主厅平底/入口领标记（不可被次级隧道/矿体覆盖）。
    pub const FLAG_PROTECT: u8 = 0x80;

    /// 创建全零（全 [`CaveKind::Solid`]、无标记位）掩码。
    pub const fn empty() -> Self {
        Self { cells: [0; 4096] }
    }

    const fn idx(lx: usize, ly: usize, lz: usize) -> usize {
        ((ly & 15) << 8) | ((lz & 15) << 4) | (lx & 15)
    }

    /// 读取指定局部格的原型类别。
    pub fn kind(&self, lx: usize, ly: usize, lz: usize) -> CaveKind {
        CaveKind::from_u8(self.cells[Self::idx(lx, ly, lz)])
    }

    /// 强制写入原型类别，保留高 4 位标记。
    pub fn set_kind(&mut self, lx: usize, ly: usize, lz: usize, k: CaveKind) {
        let cell = &mut self.cells[Self::idx(lx, ly, lz)];
        *cell = (*cell & !Self::KIND_MASK) | (k as u8);
    }

    /// 仅在未受 `FLAG_PROTECT`/`FLAG_LINED` 锁定且 `k` 优先级更高时覆盖原型类别。
    pub fn set_kind_if_higher(&mut self, lx: usize, ly: usize, lz: usize, k: CaveKind) {
        let cell = &mut self.cells[Self::idx(lx, ly, lz)];
        if *cell & (Self::FLAG_PROTECT | Self::FLAG_LINED) != 0 {
            return;
        }
        if k.priority() > CaveKind::from_u8(*cell).priority() {
            *cell = (*cell & !Self::KIND_MASK) | (k as u8);
        }
    }

    /// 读取高 4 位标记掩码（已清除低 4 位原型）。
    pub fn flags(&self, lx: usize, ly: usize, lz: usize) -> u8 {
        self.cells[Self::idx(lx, ly, lz)] & !Self::KIND_MASK
    }

    /// 叠加高 4 位标记（自动屏蔽低 4 位，避免污染原型）。
    pub fn add_flags(&mut self, lx: usize, ly: usize, lz: usize, f: u8) {
        self.cells[Self::idx(lx, ly, lz)] |= f & !Self::KIND_MASK;
    }

    /// 该格是否已被雕刻为非实心原型。
    pub fn is_open(&self, lx: usize, ly: usize, lz: usize) -> bool {
        self.kind(lx, ly, lz) != CaveKind::Solid
    }

    /// 该格是否带有 `FLAG_PROTECT` 或 `FLAG_LINED` 锁定标记。
    pub fn is_protected(&self, lx: usize, ly: usize, lz: usize) -> bool {
        self.cells[Self::idx(lx, ly, lz)] & (Self::FLAG_PROTECT | Self::FLAG_LINED) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_4096_cells_round_trip_without_bleed() {
        let mut mask = CaveMask::empty();
        assert_eq!(std::mem::size_of::<CaveMask>(), 4096);
        let flags = [
            CaveMask::FLAG_FLOODED,
            CaveMask::FLAG_LAVA,
            CaveMask::FLAG_LINED,
            CaveMask::FLAG_PROTECT,
        ];
        for ly in 0..16 {
            for lz in 0..16 {
                for lx in 0..16 {
                    let i = CaveMask::idx(lx, ly, lz);
                    let k = CaveKind::from_u8((i % 14) as u8);
                    let f = flags.iter().enumerate().fold(0, |acc, (b, &bit)| {
                        acc | if (i >> b) & 1 == 1 { bit } else { 0 }
                    });
                    mask.set_kind(lx, ly, lz, k);
                    mask.add_flags(lx, ly, lz, f | 0x0F);
                    assert_eq!(mask.kind(lx, ly, lz), k);
                    assert_eq!(mask.flags(lx, ly, lz), f);
                    assert_eq!(mask.is_open(lx, ly, lz), k != CaveKind::Solid);
                    assert_eq!(mask.is_protected(lx, ly, lz), f & 0xC0 != 0);
                }
            }
        }
    }

    #[test]
    fn set_kind_if_higher_respects_priority_and_locks() {
        let order = [
            CaveKind::Solid,
            CaveKind::MinorTunnel,
            CaveKind::SpineEdge,
            CaveKind::A2Travertine,
            CaveKind::A3CollapseDome,
            CaveKind::A4FaultRift,
            CaveKind::A6BasaltTube,
            CaveKind::A8Geode,
            CaveKind::A7Aquifer,
            CaveKind::A1Sinkhole,
        ];
        for (i, &low) in order.iter().enumerate() {
            for (j, &high) in order.iter().enumerate() {
                let mut m = CaveMask::empty();
                m.set_kind(1, 2, 3, low);
                m.set_kind_if_higher(1, 2, 3, high);
                assert_eq!(m.kind(1, 2, 3), if j > i { high } else { low });
            }
        }
        assert_eq!(
            CaveKind::A1Sinkhole.priority(),
            CaveKind::PortalCut.priority()
        );
        assert_eq!(
            CaveKind::A3CollapseDome.priority(),
            CaveKind::A5FungalVault.priority()
        );
        assert_eq!(CaveKind::A8Geode.priority(), CaveKind::A8Halite.priority());
        assert_eq!(
            CaveKind::A8Halite.priority(),
            CaveKind::A9Geothermal.priority()
        );
        for lock in [CaveMask::FLAG_PROTECT, CaveMask::FLAG_LINED] {
            let mut m = CaveMask::empty();
            m.set_kind(0, 0, 0, CaveKind::MinorTunnel);
            m.add_flags(0, 0, 0, lock);
            m.set_kind_if_higher(0, 0, 0, CaveKind::PortalCut);
            assert_eq!(m.kind(0, 0, 0), CaveKind::MinorTunnel);
        }
    }
}
