//! 世界掉落物运行时系统：物理沉降、堆叠合并、玩家拾取与拾取事件。

use crate::{codec, commands, DropCollected, DropView, DropsSnapshot, DROPS_ID};
use mw_drops::{Drops, Field};
use mw_items::ItemRegistry;
use mw_runtime::{Context, Stage, System, Wake};
use std::sync::Arc;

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
    pub(crate) items: Option<Arc<ItemRegistry>>,
    pub(crate) field: Option<Arc<dyn Field + Send + Sync>>,
    pub(crate) rev: u64,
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
            items: None,
            field: None,
            rev: 0,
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
            let flat = FlatField {
                ground_y: self.ground_y,
            };
            let field: &dyn Field = match &self.field {
                Some(f) => f.as_ref(),
                None => &flat,
            };
            let (items, fallback) = (self.items.as_deref(), self.max_stack);
            let limit = |item: u32| match items {
                Some(r) if (item as usize) < r.len() => r.max_stack(mw_items::ItemId(item)),
                _ => fallback,
            };
            self.drops.tick(dt, field, &limit);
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

    fn version(&self) -> u32 {
        if self.items.is_some() {
            codec::KEYED_VERSION
        } else {
            1
        }
    }

    fn command(&mut self, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        let out = commands::exec_cmd(self, now_ms, payload)?;
        self.rev += 1;
        Ok(out)
    }

    /// 载荷以 `0x01` 开头时是 [`crate::DropsStage`] 的编码，由编排层核对后提交，
    /// 回执输出是新的域修订（u64 小端）；否则按旧文本命令处理。
    fn command_as(&mut self, _player: u64, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        if payload.first() != Some(&1) {
            return self.command(now_ms, payload);
        }
        let stage = <crate::DropsStage as mw_runtime::action::Stage>::decode(payload)?;
        commands::check_stage(self, &stage)?;
        crate::commit(self, stage, now_ms);
        Ok(self.rev.to_le_bytes().to_vec())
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
        codec::restore_state(self, version, bytes)
    }
}
