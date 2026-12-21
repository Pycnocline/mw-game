//! 跃迁门网络后期内容组（world-gate-network-later）：核心与拨号晶体、地址卡、门信号口、
//! 门禁面板与首次跃迁奖杯的判定。能量与链路沿用 `link`，地址簿沿用 `address`。
use crate::{copy_card_cost, Address, AddressBook, BookError, CopyError, LinkPhase};

/// 没有安装升级时拨号晶体给出的地址条数（建议值，暂定）。
pub const BASE_BOOK_SLOTS: u32 = 12;

/// 门框架的显示状态：缺核心晶体时只显示轮廓。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameView {
    /// 只有轮廓，不能成链。
    Outline,
    /// 完整显示，可以运转。
    Complete,
}

/// 框架按是否装有门核心晶体决定显示状态。
pub const fn frame_view(core_installed: bool) -> FrameView {
    if core_installed {
        FrameView::Complete
    } else {
        FrameView::Outline
    }
}

/// 控制器只有在装有拨号晶体时才能拨号。
pub const fn controller_can_dial(dial_crystal_installed: bool) -> bool {
    dial_crystal_installed
}

/// 拨号晶体升级只增加条数，不会减少：返回 `current` 加 `added`，溢出时取上限。
pub const fn upgraded_slots(current: u32, added: u32) -> u32 {
    current.saturating_add(added)
}

/// 依拨号晶体当前条数造一本空地址簿；无晶体时容量为 0，加不进任何地址。
pub fn book_for_crystal(slots: Option<u32>) -> AddressBook {
    AddressBook::new(slots.unwrap_or(0))
}

/// 把地址卡上的地址写入他人的地址簿；容量满、重复、无效按 `BookError` 拒绝。
pub fn write_card(book: &mut AddressBook, card: Address, label: &str) -> Result<(), BookError> {
    book.add(card, label)
}

/// 复制地址卡要消耗的材料份数；多人游戏是否允许分享由上层策略 `shared_allowed` 给出。
pub fn card_copy_cost(multiplayer: bool, shared_allowed: bool) -> Result<u32, CopyError> {
    copy_card_cost(multiplayer, shared_allowed)
}

/// 门信号口向自动化输出的三种信号。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateSignal {
    /// 通道开启。
    Open,
    /// 来电：被叫端的链路开始拨号。
    Incoming,
    /// 通道关闭。
    Closed,
}

/// 链路相位变化对应的信号：本端是主叫时拨号阶段不发信号；被叫端进入拨号发“来电”。
/// 相位没有变化时返回 `None`。信号口只输出，不能拨号或改规则。
pub fn signal_on_change(prev: LinkPhase, now: LinkPhase, is_caller: bool) -> Option<GateSignal> {
    if prev == now {
        return None;
    }
    match now {
        LinkPhase::Dialing if !is_caller => Some(GateSignal::Incoming),
        LinkPhase::Dialing => None,
        LinkPhase::Open => Some(GateSignal::Open),
        LinkPhase::Closed => Some(GateSignal::Closed),
    }
}

/// 被叫端门禁面板：设定允许哪些地址来电。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AccessPanel {
    installed: bool,
    allowed: Vec<Address>,
}

impl AccessPanel {
    /// 装好的空面板：名单为空时拒绝所有来电。
    pub fn installed() -> Self {
        Self {
            installed: true,
            allowed: Vec::new(),
        }
    }

    /// 允许某地址来电，重复添加无效果。
    pub fn allow(&mut self, a: Address) {
        if !self.allowed.contains(&a) {
            self.allowed.push(a);
        }
    }

    /// 取消某地址的许可，返回之前是否在名单里。
    pub fn revoke(&mut self, a: Address) -> bool {
        let n = self.allowed.len();
        self.allowed.retain(|x| *x != a);
        self.allowed.len() != n
    }

    /// 来电是否被接受。未装面板时不设限；被拒绝的拨号主叫端不扣能量。
    pub fn accepts(&self, caller: Address) -> bool {
        !self.installed || self.allowed.contains(&caller)
    }

    /// 被拒绝时主叫端要扣的能量：恒为 0。
    pub const fn rejected_charge() -> u64 {
        0
    }
}

/// 首次跃迁通行奖杯：两端都由玩家建造且人员实际通过时授予。
pub const fn first_gate_trophy(caller_built: bool, callee_built: bool, passed: bool) -> bool {
    caller_built && callee_built && passed
}
