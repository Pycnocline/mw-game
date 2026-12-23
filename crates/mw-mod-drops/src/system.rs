//! 世界掉落物运行时系统：物理沉降、堆叠合并、玩家拾取与拾取事件。

use crate::space::{SpaceResolver, VoidAirField};
use crate::{
    codec, commands, DropCollected, DropEnv, DropLocation, DropView, DropsSnapshot, DROPS_ID,
};
use mw_drops::{Drops, Field};
use mw_items::ItemRegistry;
use mw_runtime::{Context, Stage, System, Wake};
use std::collections::{BTreeMap, BTreeSet};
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
    pub(crate) fixed: bool,
    pub(crate) ground_y: i32,
    pub(crate) max_stack: u32,
    pub(crate) total_spawned: u64,
    pub(crate) total_picked: u64,
    pub(crate) dirty: bool,
    pub(crate) drops: Drops,
    pub(crate) queued: Vec<DropCollected>,
    pub(crate) items: Option<Arc<ItemRegistry>>,
    pub(crate) field: Option<Arc<dyn Field + Send + Sync>>,
    pub(crate) space_resolver: Option<Arc<dyn SpaceResolver>>,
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
            fixed: false,
            ground_y: 0,
            max_stack: 64,
            total_spawned: 0,
            total_picked: 0,
            dirty: false,
            drops: Drops::new(),
            queued: Vec::new(),
            items: None,
            field: None,
            space_resolver: None,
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

    /// 物理步统一对齐决策 0011 有理 120 Hz（6 步 = 50 ms），与玩法包安装与否无关。
    fn motion(&mut self, from_ms: u64, to_ms: u64) {
        if self.drops.is_empty() || to_ms <= from_ms {
            return;
        }
        let frame = |ms| u128::from(ms) * 3 / 25;
        let (f0, f1) = (frame(from_ms), frame(to_ms));
        let steps = f1 - f0;
        let dt = 1.0 / 120.0;
        let flat = FlatField {
            ground_y: self.ground_y,
        };
        let overworld_field: &dyn Field = self.field.as_deref().unwrap_or(&flat);
        let (items, fallback) = (self.items.as_deref(), self.max_stack);
        let limit = |item: u32| match items {
            Some(r) if (item as usize) < r.len() => r.max_stack(mw_items::ItemId(item)),
            _ => fallback,
        };
        let env = DropEnv::overworld(self.drops.params.gravity, self.drops.params.terminal);
        let locs: BTreeSet<DropLocation> = self
            .drops
            .iter()
            .map(|d| self.drops.location_of(d.id))
            .collect();
        let zero_env = DropEnv::vacuum(mw_drops::FrameSample::stationary(0, [0.0; 3]));
        let void_air = VoidAirField;
        for step in 0..steps {
            let step_ms = ((f0 + step + 1) * 25).div_ceil(3) as u64;
            for loc in &locs {
                if loc.is_overworld() {
                    self.drops.tick_in(loc, dt, &env, overworld_field, &limit);
                } else if let Some((field, senv)) = self
                    .space_resolver
                    .as_ref()
                    .and_then(|r| r.resolve(loc, step_ms))
                {
                    self.drops.tick_in(loc, dt, &senv, field.as_ref(), &limit);
                } else {
                    self.drops.tick_in(loc, dt, &zero_env, &void_air, &limit);
                }
            }
            if self.drops.is_empty() {
                break;
            }
        }
    }

    /// 将掉落物推进到当前游戏毫秒（可位于两个世界刻中间）。不推进其他系统。
    pub fn sample_now(world: &mut mw_runtime::World) -> Result<(), mw_runtime::CommandError> {
        let Some((_, snap)) = world.snapshot_of::<DropsSnapshot>(DROPS_ID) else {
            return Ok(());
        };
        if snap.drop_count == 0 || snap.now_ms >= world.now_ms() {
            return Ok(());
        }
        world.install_host_result(DROPS_ID, vec![0]).map(|_| ())
    }

    /// 独立服重放交接前补一刻物理。保持世界钟不动，也不重发已消费的通知。
    pub fn replay_physics_tick(
        world: &mut mw_runtime::World,
        from_ms: u64,
        to_ms: u64,
    ) -> Result<(), mw_runtime::CommandError> {
        let mut payload = vec![0];
        payload.extend_from_slice(&from_ms.to_le_bytes());
        payload.extend_from_slice(&to_ms.to_le_bytes());
        world.install_host_result(DROPS_ID, payload).map(|_| ())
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
        self.motion(self.now_ms, now);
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
            if self.has_non_overworld_locs() {
                codec::KEYED_LOC_VERSION
            } else {
                codec::KEYED_VERSION
            }
        } else {
            1
        }
    }

    fn preflight_command(&self, player: u64, _now_ms: u64, payload: &[u8]) -> Result<(), String> {
        if player == 0 && payload.first() == Some(&0) {
            return Ok(());
        }
        commands::preflight_cmd(self, payload)
    }

    fn command(&mut self, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        let out = commands::exec_cmd(self, now_ms, payload)?;
        self.rev += 1;
        Ok(out)
    }

    /// 载荷以 `0x01` 开头时是 [`crate::DropsStage`] 的编码，由编排层核对后提交，
    /// 回执输出是新的域修订（u64 小端）；否则按旧文本命令处理。
    fn command_as(&mut self, player: u64, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        // 仅宿主零号写者可提交物理采样和重放。网络命令只接受动作或文本。
        if player == 0 && payload.first() == Some(&0) {
            if payload.len() == 1 && self.fixed && self.now_ms < now_ms {
                self.motion(self.now_ms, now_ms);
            } else {
                if payload.len() != 17 || (!self.dirty && self.drops.is_empty()) {
                    return Err("掉落物物理步非法".into());
                }
                let from = u64::from_le_bytes(payload[1..9].try_into().unwrap());
                let to = u64::from_le_bytes(payload[9..].try_into().unwrap());
                if to <= from {
                    return Err("掉落物物理步非法".into());
                }
                self.motion(from, to);
                self.queued.clear();
                self.dirty = false;
            }
            self.now_ms = now_ms;
            return Ok(Vec::new());
        }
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
                data: self.drops.data_of(d.id),
                count: d.count,
                age: d.age,
                delay: d.delay,
            })
            .collect();
        drops.sort_by_key(|d| d.id);
        let locs: BTreeMap<u64, DropLocation> = drops
            .iter()
            .filter(|d| !self.drops.is_overworld(d.id))
            .map(|d| (d.id, self.drops.location_of(d.id)))
            .collect();
        DropsSnapshot {
            now_ms: self.now_ms,
            drop_count: drops.len(),
            total_spawned: self.total_spawned,
            total_picked: self.total_picked,
            drops,
            locs,
        }
    }

    fn save(&self) -> Vec<u8> {
        codec::save_state(self)
    }

    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        codec::restore_state(self, version, bytes)
    }
}
