//! 供电：待机负载按设备逐台计，供电不足时按固定顺序停用。离线不改变任何存储内容。

use std::collections::BTreeSet;

use crate::DeviceId;

/// 控制器每块控制核待机 2 单位/秒。
pub const CORE_LOAD: u32 = 2;
/// 占通道设备各 1 单位/秒。
pub const DEVICE_LOAD: u32 = 1;
/// 驱动器每插 1 张盘另加 1 单位/秒。
pub const DISK_LOAD: u32 = 1;

/// 一台耗电设备：基础 1 加上盘数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Consumer {
    pub id: DeviceId,
    pub disks: u32,
    /// 保电：排在普通设备之后停用。
    pub protected: bool,
}

impl Consumer {
    pub fn load(&self) -> u32 {
        DEVICE_LOAD + DISK_LOAD * self.disks
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Supply {
    pub offline: BTreeSet<DeviceId>,
    /// 控制器最后停用。停用时全网离线。
    pub controller_offline: bool,
    pub load: u32,
}

/// 供电不足时先停普通设备，编号从大到小，再停保电设备，同样从大到小，
/// 直到负载不超过供给。全部设备停完仍不够才停控制器。
pub fn shed(cores: u32, devices: &[Consumer], supply: u32) -> Supply {
    let mut load = CORE_LOAD * cores + devices.iter().map(Consumer::load).sum::<u32>();
    let mut order: Vec<&Consumer> = devices.iter().collect();
    order.sort_by_key(|d| (d.protected, std::cmp::Reverse(d.id)));
    let mut offline = BTreeSet::new();
    for d in order {
        if load <= supply {
            break;
        }
        load -= d.load();
        offline.insert(d.id);
    }
    let controller_offline = load > supply;
    if controller_offline {
        load = 0;
        offline = devices.iter().map(|d| d.id).collect();
    }
    Supply {
        offline,
        controller_offline,
        load,
    }
}
