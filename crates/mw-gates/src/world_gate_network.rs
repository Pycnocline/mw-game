//! 跃迁门网络内容组（world-gate-network）：控制器显示本门地址、拨号台按文本拨号、
//! 只收货开关与通过区判定。能量、预留与批量结算沿用 `link` 模块的 `Rules` 与 `Link`。
use crate::{
    address_text, allocate_address, dial, parse_address, Accept, Address, AddressBook, DialError,
    Link, Rules,
};

/// 拨号台输入失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadError {
    /// 文本不是 8 位地址。
    Malformed,
    /// 地址合法但拨号失败，例如未知地址或能量不足；失败时不扣能量。
    Dial(DialError),
}

/// 开门所需能量：基础能量加每航段能量；溢出返回 `None`。
pub fn open_cost(rules: &Rules, segments: u32) -> Option<u64> {
    rules
        .per_segment
        .checked_mul(u64::from(segments))?
        .checked_add(rules.base_cost)
}

/// 控制器显示的本门地址：只由世界种子与建造序号决定，不能由坐标推算。
pub fn controller_address(world_seed: i64, serial: u64) -> (Address, String) {
    let a = allocate_address(world_seed, serial);
    (a, address_text(a))
}

/// 拨号台：输入地址文本（大小写不限），在地址簿里查到才拨号并扣能量。
pub fn dial_from_pad(
    rules: &Rules,
    caller_energy: &mut u64,
    book: &AddressBook,
    text: &str,
    segments: u32,
    now_ms: u64,
) -> Result<Link, PadError> {
    let callee = parse_address(text.trim()).ok_or(PadError::Malformed)?;
    dial(rules, caller_energy, book, callee, segments, now_ms).map_err(PadError::Dial)
}

/// 被叫端打开“只收货”开关后的接收模式：收货物，不收人员。
pub const fn receive_only() -> Accept {
    Accept {
        people: false,
        cargo: true,
    }
}

/// 通过区的人员判定：链路已开启且被叫端接收人员时才允许通过。
pub fn pass_zone_open(link: &Link) -> bool {
    link.allows_people()
}

/// 两端都由玩家亲自建造时才能成链；门不会在世界里自动生成。
pub const fn both_ends_built(caller_built: bool, callee_built: bool) -> bool {
    caller_built && callee_built
}
