//! 身体改装与护符：改装舱的 5 个槽、四个改装项目，护符位与三种护符。
//!
//! 数值只取登记册说明列：改装舱 5 槽；夜视、高跳、耐热占 1 槽，负重扩展占 2 槽，
//! 卸下返还一半成本；护符位 2 个且同种不可重复；谐囊护符随身储 128 谐、只装一种；
//! 吸附护符 3 格。成本、谐质种类等没给的值由调用方传入。全部整数，无随机。

use std::collections::BTreeSet;

/// 改装舱的改装槽数。
pub const POD_SLOTS: u8 = 5;
/// 护符位个数（提议）。
pub const CHARM_SLOTS: usize = 2;
/// 谐囊护符的随身储量（谐，提议）。
pub const POUCH_CAP: u32 = 128;
/// 吸附护符的吸附范围（格，提议）。
pub const MAGNET_RADIUS: i32 = 3;
/// 感应护符每刻耗能：不耗能。
pub const SENSOR_ENERGY: u32 = 0;
/// 研究项：护符解锁的内容 id：护符位与三种护符。
pub const TRINKET_UNLOCKS: [&str; 4] = [
    "base:charm_slot",
    "base:charm_pouch",
    "base:charm_sensor",
    "base:charm_magnet",
];

/// 改装项目。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Augment {
    /// 夜视。
    NightVision,
    /// 高跳。
    HighJump,
    /// 耐热。
    HeatResist,
    /// 负重扩展。
    LoadExt,
}

impl Augment {
    /// 登记册 id。
    pub fn id(self) -> &'static str {
        match self {
            Augment::NightVision => "base:augment_night_vision",
            Augment::HighJump => "base:augment_high_jump",
            Augment::HeatResist => "base:augment_heat_resist",
            Augment::LoadExt => "base:augment_load_ext",
        }
    }

    /// 占用的槽数。
    pub fn slots(self) -> u8 {
        match self {
            Augment::LoadExt => 2,
            _ => 1,
        }
    }
}

/// 卸下改装项目的返还：一半成本，向下取整（说明列没写取整方向）。
pub fn refund(cost: u32) -> u32 {
    cost / 2
}

/// 改装舱操作的错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PodError {
    /// 剩余槽数不足。
    NoRoom {
        /// 还需要的槽数。
        need: u8,
        /// 剩余槽数。
        free: u8,
    },
    /// 没有装这个项目。
    NotInstalled,
}

/// 一个玩家的改装舱状态：已装项目及各自付出的成本。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AugmentPod {
    installed: Vec<(Augment, u32)>,
}

impl AugmentPod {
    /// 空舱。
    pub fn new() -> AugmentPod {
        AugmentPod::default()
    }

    /// 已占用槽数。
    pub fn used(&self) -> u8 {
        self.installed.iter().map(|(a, _)| a.slots()).sum()
    }

    /// 剩余槽数。
    pub fn free(&self) -> u8 {
        POD_SLOTS - self.used()
    }

    /// 是否已装某项目。
    pub fn has(&self, a: Augment) -> bool {
        self.installed.iter().any(|(x, _)| *x == a)
    }

    /// 装入项目，记下付出的成本；槽不够则拒绝且不改状态。
    pub fn install(&mut self, a: Augment, cost: u32) -> Result<(), PodError> {
        if a.slots() > self.free() {
            return Err(PodError::NoRoom {
                need: a.slots(),
                free: self.free(),
            });
        }
        self.installed.push((a, cost));
        Ok(())
    }

    /// 卸下项目，返回返还的成本（付出成本的一半）。
    pub fn remove(&mut self, a: Augment) -> Result<u32, PodError> {
        let i = self
            .installed
            .iter()
            .position(|(x, _)| *x == a)
            .ok_or(PodError::NotInstalled)?;
        Ok(refund(self.installed.remove(i).1))
    }
}

/// 护符种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Charm {
    /// 谐囊护符。
    Pouch,
    /// 感应护符。
    Sensor,
    /// 吸附护符。
    Magnet,
}

impl Charm {
    /// 登记册 id。
    pub fn id(self) -> &'static str {
        match self {
            Charm::Pouch => "base:charm_pouch",
            Charm::Sensor => "base:charm_sensor",
            Charm::Magnet => "base:charm_magnet",
        }
    }
}

/// 装护符的错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CharmError {
    /// 两个护符位都已占用。
    Full,
    /// 同种护符不可重复装。
    Duplicate,
}

/// 玩家界面上独立于装备的护符位。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CharmBar {
    worn: BTreeSet<Charm>,
}

impl CharmBar {
    /// 空护符位。
    pub fn new() -> CharmBar {
        CharmBar::default()
    }

    /// 装上护符。
    pub fn equip(&mut self, c: Charm) -> Result<(), CharmError> {
        if self.worn.contains(&c) {
            return Err(CharmError::Duplicate);
        }
        if self.worn.len() >= CHARM_SLOTS {
            return Err(CharmError::Full);
        }
        self.worn.insert(c);
        Ok(())
    }

    /// 摘下护符，返回之前是否装着。
    pub fn unequip(&mut self, c: Charm) -> bool {
        self.worn.remove(&c)
    }

    /// 是否装着某护符。
    pub fn has(&self, c: Charm) -> bool {
        self.worn.contains(&c)
    }
}

/// 谐囊护符：随身储 128 谐，只装一种谐质（键由调用方给）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pouch {
    kind: Option<String>,
    amount: u32,
}

impl Pouch {
    /// 空囊。
    pub fn new() -> Pouch {
        Pouch::default()
    }

    /// 存量。
    pub fn amount(&self) -> u32 {
        self.amount
    }

    /// 存入谐质，返回实际存入量；囊里已有别的种类时返回 `None`（不收）。
    pub fn deposit(&mut self, kind: &str, n: u32) -> Option<u32> {
        match &self.kind {
            Some(k) if k != kind => return None,
            _ => {}
        }
        let take = n.min(POUCH_CAP - self.amount);
        if take > 0 {
            self.kind = Some(kind.to_owned());
            self.amount += take;
        }
        Some(take)
    }

    /// 优先从囊里取：返回 `(囊里取到的量, 还需别处补的量)`。种类不符时全部要别处补。
    pub fn draw_first(&mut self, kind: &str, want: u32) -> (u32, u32) {
        if self.kind.as_deref() != Some(kind) {
            return (0, want);
        }
        let got = want.min(self.amount);
        self.amount -= got;
        if self.amount == 0 {
            self.kind = None;
        }
        (got, want - got)
    }
}

/// 吸附护符：开启时，各轴距离都不超过 3 格的掉落物被吸附（距离取各轴最大值，提议）。
pub fn magnet_attracts(enabled: bool, dx: i32, dy: i32, dz: i32) -> bool {
    enabled && dx.abs().max(dy.abs()).max(dz.abs()) <= MAGNET_RADIUS
}
