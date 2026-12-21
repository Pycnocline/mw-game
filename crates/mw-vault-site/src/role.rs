//! 方块名到库网角色的对应。只看名字，不看编号，换了方块表也不会错位。

use std::collections::BTreeMap;

use mw_vault::channels::{line_color, DeviceKind, LineKind};
use mw_world::{BlockId, BlockRegistry};

/// 一个库网方块在网络里的身份。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// 线缆和它的颜色编号，0 表示没染色。
    Line(LineKind, u8),
    Core,
    /// 占 1 条通道的设备。
    Device(DeviceKind),
}

/// 方块名（不含 `base:`）对应的角色。不是网络方块返回 `None`。
pub fn role_of(name: &str) -> Option<Role> {
    let name = name.strip_prefix("base:").unwrap_or(name);
    if let Some((base, color)) = line_color(name) {
        let kind = if base.ends_with("trunk") {
            LineKind::Trunk
        } else {
            LineKind::Light
        };
        return Some(Role::Line(kind, color));
    }
    Some(match name {
        "vault_hub_core" => Role::Core,
        "vault_rack" => Role::Device(DeviceKind::Rack),
        "vault_port_ext" | "vault_port_ext_fluid" => Role::Device(DeviceKind::ExtPort),
        "vault_port_feed" | "vault_assembler" => Role::Device(DeviceKind::Feed),
        "vault_port_gate" => Role::Device(DeviceKind::Gate),
        n if n.starts_with("vault_term") => Role::Device(DeviceKind::Terminal),
        _ => return None,
    })
}

/// 从方块表里挑出所有库网方块。
pub fn classify(reg: &dyn BlockRegistry) -> BTreeMap<BlockId, Role> {
    (0..reg.len())
        .filter_map(|i| {
            let id = BlockId(i as u32);
            let name = reg.def(id)?.name.as_str();
            role_of(name).map(|r| (id, r))
        })
        .collect()
}
