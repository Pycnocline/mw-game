//! 世界掉落物运行时系统：物理沉降、堆叠合并、玩家拾取与拾取事件。

use crate::{codec, commands, DROPS_ID};
use mw_drops::{Drops, Field};
use mw_runtime::{Context, Stage, System, Wake};

struct FlatField {
    ground_y: i32,
}

impl Field for FlatField {
    fn solid(&self, cell: [i32; 3]) -> bool {
        cell[1] <= self.ground_y
    }

    fn wet(&self, _cell: [i32; 3]) -> bool {
        false
    }

    fn flow(&self, _cell: [i32; 3]) -> [f32; 2] {
        [0.0; 2]
    }
}

/// 单次玩家靠近拾取掉落物后向同刻后续阶段发出的事件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DropCollected {
    /// 拾取到的物品编号。
    pub item: u32,
    /// 实际拾取的数量。
    pub count: u32,
}

/// 单个世界掉落物的只读视图。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DropView {
    /// 掉落物稳定编号。
    pub id: u64,
    /// 当前位置，单位米。
    pub pos: [f32; 3],
    /// 当前速度，单位米每秒。
    pub vel: [f32; 3],
    /// 物品编号。
    pub item: u32,
    /// 堆叠数量。
    pub count: u32,
    /// 已存在时长，单位秒。
    pub age: f32,
    /// 剩余拾取冷却时间，单位秒。
    pub delay: f32,
}

/// 世界掉落物系统可跨线程读取的只读快照。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DropsSnapshot {
    /// 当前推进到的游戏毫秒。
    pub now_ms: u64,
    /// 当前世界中的掉落物堆数量。
    pub drop_count: usize,
    /// 自开局或读档以来累计生成的物品总件数。
    pub total_spawned: u64,
    /// 自开局或读档以来累计被拾取的物品总件数。
    pub total_picked: u64,
    /// 当前全部掉落物视图，按编号升序排列。
    pub drops: Vec<DropView>,
}

/// 管理世界掉落物重力沉降、同种合并与玩家靠近拾取的运行时系统。
pub struct DropsSystem {
    pub(crate) now_ms: u64,
    pub(crate) ground_y: i32,
    pub(crate) max_stack: u32,
    pub(crate) total_spawned: u64,
    pub(crate) total_picked: u64,
    pub(crate) dirty: bool,
    pub(crate) drops: Drops,
    pub(crate) queued: Vec<DropCollected>,
}

impl Default for DropsSystem {
    fn default() -> Self {
        Self::empty()
    }
}

impl DropsSystem {
    /// 构造默认地面高度 `0`、默认最大堆叠 `64` 的空掉落物系统。
    pub fn empty() -> Self {
        Self {
            now_ms: 0,
            ground_y: 0,
            max_stack: 64,
            total_spawned: 0,
            total_picked: 0,
            dirty: false,
            drops: Drops::new(),
            queued: Vec::new(),
        }
    }

    /// 构造指定地面格坐标与最大堆叠上限的空掉落物系统。
    pub fn with_ground(ground_y: i32, max_stack: u32) -> Result<Self, &'static str> {
        if max_stack == 0 {
            return Err("max_stack must be > 0");
        }
        Ok(Self {
            ground_y,
            max_stack,
            ..Self::empty()
        })
    }

    pub(crate) fn item_sum(&self) -> u64 {
        self.drops.iter().map(|d| u64::from(d.count)).sum()
    }

    fn wake(&self) -> Wake {
        if !self.drops.is_empty() || !self.queued.is_empty() || self.dirty {
            Wake::EveryTick
        } else {
            Wake::Idle
        }
    }
}

impl System for DropsSystem {
    type Snapshot = DropsSnapshot;

    fn name(&self) -> &'static str {
        DROPS_ID
    }

    fn writes(&self) -> &[&'static str] {
        &["base:item_drop"]
    }

    fn stage(&self) -> Stage {
        Stage::Sim
    }

    fn first_wake(&self) -> Wake {
        self.wake()
    }

    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let moving = !self.drops.is_empty();
        let now = ctx.now_ms();
        if !self.drops.is_empty() && now > self.now_ms {
            let dt = (now - self.now_ms) as f32 / 1000.0;
            let field = FlatField {
                ground_y: self.ground_y,
            };
            let max_stack = self.max_stack;
            self.drops.tick(dt, &field, &|_| max_stack);
        }
        self.now_ms = now;
        for ev in self.queued.drain(..) {
            ctx.emit(ev);
        }
        if self.dirty || moving {
            self.dirty = false;
            ctx.changed();
        }
        self.wake()
    }

    fn command(&mut self, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        commands::exec_cmd(self, now_ms, payload)
    }

    fn snapshot(&self) -> DropsSnapshot {
        let mut drops: Vec<DropView> = self
            .drops
            .iter()
            .map(|d| DropView {
                id: d.id,
                pos: d.pos,
                vel: d.vel,
                item: d.item,
                count: d.count,
                age: d.age,
                delay: d.delay,
            })
            .collect();
        drops.sort_by_key(|d| d.id);
        DropsSnapshot {
            now_ms: self.now_ms,
            drop_count: drops.len(),
            total_spawned: self.total_spawned,
            total_picked: self.total_picked,
            drops,
        }
    }

    fn save(&self) -> Vec<u8> {
        codec::save_state(self)
    }

    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        codec::restore_state(self.version(), version, bytes)
    }
}
