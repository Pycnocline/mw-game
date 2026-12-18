//! 库网与盘架运行时系统：通道验证、盘架存储装配、权限校验与存取事件。

use crate::{codec, commands, Network, VAULT_ID};
use mw_runtime::{Context, Stage, System, Wake};
use mw_vault::access::Acl;
use mw_vault::channels::{DeviceKind, Verdict};
use mw_vault::media::{Medium, Store};
use mw_vault_site::{Racks, Role, Site, SLOTS};
use std::collections::BTreeMap;

/// 单次库网存入或取出资源完成后向同刻后续阶段发出的事件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VaultChanged {
    /// 发生存取的终端坐标。
    pub terminal: [i32; 3],
    /// 资源介质类型（物品或流体）。
    pub medium: Medium,
    /// 资源种类编号。
    pub key: u32,
    /// 数量变化：正值表示存入，负值表示取出。
    pub delta: i64,
}

/// 单个驱动器盘架的只读视图。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RackView {
    /// 盘架方块格坐标。
    pub pos: [i32; 3],
    /// 当前是否已接入在线库网通道。
    pub online: bool,
    /// 盘架内当前插入的存储盘数量。
    pub disks: usize,
    /// 盘架内物品介质累计占用总量。
    pub used_items: u64,
    /// 盘架内流体介质累计占用总量（毫升）。
    pub used_fluids: u64,
}

/// 库网与盘架系统可跨线程读取的只读快照。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VaultSnapshot {
    /// 当前推进到的游戏毫秒。
    pub now_ms: u64,
    /// 已摆放的库网方块总数。
    pub placed_count: usize,
    /// 当前在线占通道设备数。
    pub online_devices: usize,
    /// 当前驱动器盘架总数。
    pub rack_count: usize,
    /// 全部盘架内存储盘总数。
    pub disk_count: usize,
    /// 自开局或读档以来累计存入的资源总量。
    pub total_inserted: u64,
    /// 自开局或读档以来累计取出的资源总量。
    pub total_extracted: u64,
    /// 全部盘架只读视图，按坐标升序排列。
    pub racks: Vec<RackView>,
    /// 待重装盘号与其介质、实际货量，按编号升序。
    pub detached: BTreeMap<u64, (Medium, u64)>,
}

/// 管理库网拓扑、盘架存储盘、访问权限表与存取事件的运行时系统。
pub struct VaultSystem {
    pub(crate) now_ms: u64,
    pub(crate) net: Network,
    pub(crate) detached: BTreeMap<u64, Store>,
    pub(crate) issued: u64,
    pub(crate) acl: Acl,
    pub(crate) total_inserted: u64,
    pub(crate) total_extracted: u64,
    pub(crate) dirty: bool,
    pub(crate) queued: Vec<VaultChanged>,
}

impl Default for VaultSystem {
    fn default() -> Self {
        Self::empty()
    }
}

impl VaultSystem {
    /// 构造默认管理员为玩家 `1` 的空库网系统。
    pub fn empty() -> Self {
        Self {
            now_ms: 0,
            net: Network {
                site: Site::default(),
                racks: Racks::new(),
            },
            detached: BTreeMap::new(),
            issued: 0,
            acl: Acl::new(1),
            total_inserted: 0,
            total_extracted: 0,
            dirty: false,
            queued: Vec::new(),
        }
    }

    pub(crate) fn detach(&mut self, disk: Store) {
        self.issued += 1;
        self.detached.insert(self.issued, disk);
    }

    fn wake(&self) -> Wake {
        if self.dirty || !self.queued.is_empty() {
            Wake::EveryTick
        } else {
            Wake::Idle
        }
    }
}

impl System for VaultSystem {
    type Snapshot = VaultSnapshot;

    fn name(&self) -> &'static str {
        VAULT_ID
    }

    fn stage(&self) -> Stage {
        Stage::Sim
    }

    fn first_wake(&self) -> Wake {
        Wake::Idle
    }

    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        self.now_ms = ctx.now_ms();
        for ev in self.queued.drain(..) {
            ctx.emit(ev);
        }
        if self.dirty {
            self.dirty = false;
            ctx.changed();
        }
        self.wake()
    }

    fn command(&mut self, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        commands::exec_cmd(self, None, now_ms, payload)
    }

    fn command_as(&mut self, player: u64, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        commands::exec_cmd(self, Some(player), now_ms, payload)
    }

    fn wake_after_command(&self, _: u64) -> Option<Wake> {
        Some(self.wake())
    }

    fn writes(&self) -> &[&'static str] {
        &["base:vault_racks"]
    }

    fn snapshot(&self) -> VaultSnapshot {
        let verdicts = self.net.site.verdicts();
        let online_devices = verdicts.values().filter(|v| v.online()).count();
        let mut placed_count = 0usize;
        let mut disk_count = 0usize;
        let mut racks = Vec::new();
        for (pos, role) in self.net.site.placed() {
            placed_count += 1;
            if matches!(role, Role::Device(DeviceKind::Rack)) {
                let disks = self.net.racks.disks_in(pos);
                disk_count += disks;
                let mut used_items = 0u64;
                let mut used_fluids = 0u64;
                for slot in 0..SLOTS {
                    if let Some(d) = self.net.racks.disk(pos, slot) {
                        match d.medium {
                            Medium::Item => used_items += d.used(),
                            Medium::Fluid => used_fluids += d.used(),
                        }
                    }
                }
                racks.push(RackView {
                    pos: [pos.x, pos.y, pos.z],
                    online: verdicts.get(&pos).is_some_and(Verdict::online),
                    disks,
                    used_items,
                    used_fluids,
                });
            }
        }
        VaultSnapshot {
            now_ms: self.now_ms,
            placed_count,
            online_devices,
            rack_count: racks.len(),
            disk_count,
            total_inserted: self.total_inserted,
            total_extracted: self.total_extracted,
            racks,
            detached: self
                .detached
                .iter()
                .map(|(&id, d)| (id, (d.medium, d.used())))
                .collect(),
        }
    }

    fn save(&self) -> Vec<u8> {
        codec::save_state(self)
    }

    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        codec::restore_state(self.version(), version, bytes)
    }
}
