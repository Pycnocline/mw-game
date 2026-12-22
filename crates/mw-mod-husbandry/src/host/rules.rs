//! 牧场宿主：存读、饲槽交互与每步推进的规则，两个宿主共用同一份。

use super::iface::{PastureHost, PenPos};
use crate::{HusbandryModule, HusbandrySystem, Pasture};
use mw_runtime::local::Interval;
use mw_world::{BlockPos, ChunkPos, WorldEvent};
use std::collections::BTreeSet;

/// 点击饲槽的结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TroughUse {
    /// 放入了一份饲料。
    Fed,
    /// 开始了繁殖。
    Bred,
    /// 取走了暂存产出，按物品键有序。
    Took(Vec<(String, u32)>),
    /// 没有可做的事。
    Idle,
}

/// 牧场的宿主状态：规则系统与待重新检查的区块。可克隆，服务端核对阶段在副本上试算。
#[derive(Clone)]
pub struct HusbandryHost {
    sys: HusbandrySystem,
    dirty: BTreeSet<ChunkPos>,
}

impl Default for HusbandryHost {
    fn default() -> Self {
        Self::new()
    }
}

fn chunk_of(pos: PenPos) -> ChunkPos {
    BlockPos::new(pos[0], pos[1], pos[2]).chunk()
}

fn fresh() -> HusbandrySystem {
    HusbandryModule::system(0).expect("built-in husbandry rules are valid")
}

impl HusbandryHost {
    /// 空牧场。
    pub fn new() -> Self {
        Self {
            sys: fresh(),
            dirty: BTreeSet::new(),
        }
    }

    /// 读 [`super::HUSBANDRY_DOMAIN`] 的字节；没有时回退到旧版 `husbandry_pens` 域的字节。
    pub fn load(&mut self, state: Option<&[u8]>, legacy: Option<&[u8]>) -> Result<(), String> {
        self.sys = if let Some(bytes) = state {
            fresh().from_domain(bytes)?
        } else if let Some(bytes) = legacy {
            let mut sys = fresh();
            *sys.pasture_mut() = Pasture::from_legacy(bytes)?;
            sys
        } else {
            fresh()
        };
        self.dirty = self
            .sys
            .pasture()
            .pens()
            .keys()
            .map(|p| chunk_of(*p))
            .collect();
        Ok(())
    }

    /// [`super::HUSBANDRY_DOMAIN`] 的字节。
    pub fn save(&self) -> Vec<u8> {
        self.sys.to_domain()
    }

    /// 牧场只读视图。
    pub fn pasture(&self) -> &Pasture {
        self.sys.pasture()
    }

    /// 该生物是否已归属某个畜栏；归属的不能打猎。
    pub fn penned(&self, actor: u64) -> bool {
        self.sys
            .pasture()
            .pens()
            .values()
            .any(|p| p.actors.contains(&actor))
    }

    /// 没有任何畜栏。
    pub fn is_empty(&self) -> bool {
        self.sys.pasture().pens().is_empty()
    }

    /// 放入一份饲料并推进到 `now`；调用方已经扣掉主手的一份。
    pub fn feed(&mut self, pos: PenPos, now: u64, host: &mut dyn PastureHost) -> TroughUse {
        let pasture = self.sys.pasture_mut();
        pasture.ensure(pos);
        pasture.add_fodder(pos, now, host);
        TroughUse::Fed
    }

    /// 没有饲料可放时点击饲槽：先尝试繁殖，否则取走暂存产出。
    pub fn use_idle(&mut self, pos: PenPos, now: u64) -> TroughUse {
        let pasture = self.sys.pasture_mut();
        pasture.ensure(pos);
        if pasture.try_breed(pos, now) {
            return TroughUse::Bred;
        }
        let taken: Vec<_> = pasture.take_produced(pos).into_iter().collect();
        if taken.is_empty() {
            TroughUse::Idle
        } else {
            TroughUse::Took(taken)
        }
    }

    /// 拆除饲槽：撤销畜栏，返回遗留的暂存产出。
    pub fn break_trough(&mut self, pos: PenPos) -> Vec<(String, u32)> {
        self.sys
            .pasture_mut()
            .remove(pos)
            .map(|e| e.produced.into_iter().collect())
            .unwrap_or_default()
    }

    /// 推进一步：先吸收区块装入，把生物绑定到畜栏，再把已加载的畜栏推进到 `now`。
    /// 返回这一步是否检查过畜栏。
    pub fn step(
        &mut self,
        now: u64,
        events: &[WorldEvent],
        time: Interval,
        host: &mut dyn PastureHost,
    ) -> bool {
        for ev in events {
            if let WorldEvent::ChunkLoaded(chunk) = *ev {
                self.dirty.insert(chunk);
            }
        }
        self.sys.populate_herds(&self.dirty, host);
        self.sys.pasture_mut().bind(now, &*host);
        if time.to == time.from && self.dirty.is_empty() {
            return false;
        }
        let keys: Vec<PenPos> = self
            .sys
            .pasture()
            .pens()
            .keys()
            .copied()
            .filter(|p| {
                self.dirty.contains(&chunk_of(*p)) || (time.to > time.from && host.loaded(*p))
            })
            .collect();
        self.dirty.clear();
        for pos in keys {
            self.sys.pasture_mut().advance_pen(pos, now, host);
        }
        true
    }
}
