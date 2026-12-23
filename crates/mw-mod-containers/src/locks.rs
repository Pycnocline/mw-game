//! 依坐标记录放置者。上锁后玩家和设备分别走 Lock 的授权规则。

use mw_logistics::logistics_x_later::{Actor, Lock, Ports, PORTS};
use std::{collections::BTreeMap, sync::Arc};

/// 玩家名单的协议上限，限制单窗口数据大小及规则库名单查找成本。
pub const MAX_PLAYERS: usize = 256;
/// 与箱子同时保存的独立存档域，旧存档没有时保持开放。
pub const LOCKS_STATE: &str = "container-locks";

/// 可装锁的箱罐，返回箱子格数，储罐用零表示。
pub fn lock_slots(name: &str) -> Option<usize> {
    if crate::dock::dock(name).is_some() {
        return Some(crate::dock::DOCK_SLOTS);
    }
    Some(match name.strip_prefix("base:")? {
        "chest" => 27,
        "crafter" => 10,
        "hopper" | "hopper_east" | "hopper_south" | "hopper_west" | "hopper_floor" => 5,
        "chest_copper" | "chest_t1" => 36,
        "chest_iron" | "chest_t2" | "chest_blast" => 54,
        "chest_t3" | "warehouse" => 72,
        "chest_display" => 24,
        "drawer_1" | "drawer_convert" | "buffer_chest_t0" => 1,
        "drawer_2" | "drawer_slim_2" | "buffer_chest_t1" => 2,
        "drawer_4" | "drawer_slim_4" | "buffer_chest_t2" => 4,
        "buffer_chest_t3" => 9,
        "tank" | "tank_t1" | "tank_t2" | "tank_blast" | "mass_tank_t0" | "mass_tank_t1"
        | "mass_tank_t2" | "mass_tank_t3" | "mass_tank_t4" | "mass_tank_t5" | "mass_tank_t6"
        | "mass_tank_t7" => 0,
        _ => return None,
    })
}

/// 容器归属与锁。完整保存会话玩家号，绝不截断后当成其他玩家。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Access {
    pub(crate) owner: u64,
    pub(crate) lock: Option<Lock>,
}

impl Access {
    /// 新放置的箱罐尚未上锁。
    pub fn placed(owner: u64) -> Self {
        Self { owner, lock: None }
    }

    /// 放置者。
    pub fn owner(&self) -> u64 {
        self.owner
    }

    /// 是否装有锁。
    pub fn locked(&self) -> bool {
        self.lock.is_some()
    }

    /// 放置者以外的授权玩家。
    pub fn players(&self) -> &[u32] {
        self.lock.as_ref().map_or(&[], Lock::players)
    }

    /// 按设备编号核对。1 至 6 为各面，7 为内置缓冲箱排出器。
    pub fn device(&self, id: u32) -> bool {
        self.lock
            .as_ref()
            .is_none_or(|l| l.allows(Actor::Device(id)))
    }

    /// 每次开窗、存取均须按当前授权重新核对。
    pub fn allows(&self, who: u64) -> bool {
        self.owner == who
            || self.lock.as_ref().is_none_or(|l| {
                who != 0 && u32::try_from(who).is_ok_and(|id| l.allows(Actor::Player(id)))
            })
    }

    // 规则的编号是 u32。超出范围的放置者在本锁内部用保留号 0，先核对完整会话编号。
    fn owner_key(&self) -> u32 {
        u32::try_from(self.owner).unwrap_or(0)
    }

    /// 仅所有者能安装或拆下锁。
    pub fn install(&mut self, who: u64, install: bool) -> bool {
        if who != self.owner || install == self.locked() {
            return false;
        }
        self.lock = install.then(|| Lock::new(self.owner_key()));
        true
    }

    /// 仅所有者能修改授权。不存在的撤销和重复授权均拒绝。
    pub fn edit(&mut self, who: u64, device: bool, id: u32, grant: bool) -> bool {
        if who != self.owner || id == 0 {
            return false;
        }
        let key = self.owner_key();
        let Some(lock) = &mut self.lock else {
            return false;
        };
        let actor = if device {
            if id > PORTS {
                return false;
            }
            Actor::Device(id)
        } else {
            if id == key || (grant && lock.players().len() >= MAX_PLAYERS) {
                return false;
            }
            Actor::Player(id)
        };
        if lock.allows(actor) == grant {
            return false;
        }
        if grant {
            lock.grant(key, actor)
        } else {
            lock.revoke(key, actor)
        }
    }
}

/// 一个维度的容器锁。装配时管线只取得本格的权限位图。
#[derive(Debug, Default)]
pub struct Locks {
    pub(crate) rows: BTreeMap<[i32; 3], Arc<Access>>,
    ports: Ports,
}

impl Clone for Locks {
    fn clone(&self) -> Self {
        let mut out = Locks::default();
        for (&pos, row) in &self.rows {
            out.set(pos, Some(row.clone()));
        }
        out
    }
}

impl Locks {
    /// 是否没有放置者记录。
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// 查询目标格，不复制授权名单。
    pub fn get(&self, pos: [i32; 3]) -> Option<&Arc<Access>> {
        self.rows.get(&pos)
    }

    /// 未登记的旧容器开放。
    pub fn allows(&self, pos: [i32; 3], who: u64) -> bool {
        self.get(pos).is_none_or(|a| a.allows(who))
    }

    /// 连接本维度的管线。
    pub fn ports(&self) -> &Ports {
        &self.ports
    }

    /// 提交已核对的单格差量；拆除时传 None。
    pub fn set(&mut self, pos: [i32; 3], next: Option<Arc<Access>>) {
        if let Some(next) = next {
            self.ports.update(pos, next.lock.as_ref());
            self.rows.insert(pos, next);
        } else if self.rows.remove(&pos).is_some() {
            self.ports.remove(pos);
        }
    }
}
