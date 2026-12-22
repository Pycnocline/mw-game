//! 方块名到库网角色的对应。只看名字，不看编号，换了方块表也不会错位。

use std::collections::BTreeMap;

use mw_vault::channels::{line_color, DeviceKind, LineKind};
use mw_vault::compute::Supply;
use mw_world::{BlockId, BlockRegistry};

/// 一个库网方块在网络里的身份。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// 线缆和它的颜色编号，0 表示没染色。
    Line(LineKind, u8),
    Core,
    /// 处理核和它的路数。不导电，贴着控制核时增加同时能做的订单数。
    Processor(u8),
    /// 巨库的储量块。不导电，叠在巨库控制器上方算容量。
    BulkCell,
    /// 占 1 条通道的设备。
    Device(DeviceKind),
}

impl Role {
    /// 这个方块给所在分区添的算力。新的算力设备只改这里。
    pub fn supply(self) -> Option<Supply> {
        match self {
            Role::Core => Some(Supply::CORE),
            Role::Processor(lanes) => Some(Supply::lanes(u32::from(lanes))),
            Role::Line(..) | Role::Device(_) | Role::BulkCell => None,
        }
    }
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
        "vault_proc_core_t1" => Role::Processor(1),
        "vault_proc_core_t2" => Role::Processor(2),
        "vault_proc_core_t3" => Role::Processor(4),
        "vault_proc_core_t4" => Role::Processor(8),
        "vault_rack" => Role::Device(DeviceKind::Rack),
        "vault_bulk_core" => Role::Device(DeviceKind::BulkItem),
        "vault_bulk_core_fluid" => Role::Device(DeviceKind::BulkFluid),
        "vault_bulk_cell" => Role::BulkCell,
        "vault_port_ext" | "vault_port_ext_fluid" | "vault_port_in" | "vault_port_out" => {
            Role::Device(DeviceKind::ExtPort)
        }
        "vault_port_feed" | "vault_assembler" => Role::Device(DeviceKind::Feed),
        "vault_port_signal" => Role::Device(DeviceKind::Signal),
        "vault_port_gate" => Role::Device(DeviceKind::Gate),
        "vault_wireless_point" => Role::Device(DeviceKind::Terminal),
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
