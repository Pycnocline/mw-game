//! 附着空间的持久化：`SpaceHost::{open, save}`。
//!
//! 恢复时严格校验版本、有限数与维度标识，先对齐精确游戏时刻再做坐标换算，
//! 保留非零速度、接触/蹲伏、显式约束、熔星炉归属与未知扩展行；旧档外甲板或低转速启用柔和安全绳并提示。
use super::{draw, fleet, SpaceHost, Stash};
use crate::saving::Saving;
use mw_motion::Time;
use mw_save::StateStore;
use mw_space_store::{SpaceKey, Spaces};
use mw_space_walk::{
    decode_ring_state, encode_ring_state, legacy_ring_recovery, ring_shape_of, Rider,
    RingSaveState, SavedRingPlayer, RING_NOTE_VERSION,
};
use mw_world::{BlockPos, BlockRegistry, Registry};
use std::sync::Arc;

impl SpaceHost {
    /// 读本维度的附着空间，没存过就是空的。读不出、版本未知、损坏或跨维度时拒绝开档，免得下次保存覆盖。
    pub(crate) fn open(
        registry: &Arc<Registry>,
        saving: Option<&Saving>,
        slots: mw_stream::SlotMap,
        dim_id: &str,
        now_ms: u64,
    ) -> Result<Self, String> {
        let mut host = Self {
            registry: Some(registry.clone()),
            yard: Some(fleet::Yard::open(registry)?),
            painter: draw::Painter::new(slots),
            strays: true,
            now_ms,
            ..Self::default()
        };
        let Some(saving) = saving else {
            return Ok(host);
        };
        host.towers = saving.with_store(|store| crate::sky_towers::open(store))?;
        let read = saving.with_store(|store| Spaces::load(store, registry.as_ref()));
        let (spaces, ledger, missing) = read.map_err(|e| format!("存档里的附着空间读不出：{e}"))?;
        if !missing.is_empty() {
            eprintln!(
                "附着空间里有不认识的方块，按空气读取：{}",
                missing.join("、")
            );
        }
        let yard = host.yard.as_mut().ok_or("车队没有建好")?;
        if let Some(key) = yard.restore_in(&spaces, dim_id).first() {
            return Err(format!("存档里 {} 号载具的状态读不出或维度不匹配", key.0));
        }
        let vehicles: Vec<SpaceKey> = yard.fleet.keys().collect();
        for (key, space) in spaces.iter().filter(|(k, _)| !vehicles.contains(k)) {
            let state = decode_ring_state(space.note())
                .map_err(|e| format!("存档里 {} 号附着空间读不出：{e}", key.0))?;
            state
                .check_dim(dim_id)
                .map_err(|e| format!("存档里 {} 号附着空间跨维度附着被拒绝：{e}", key.0))?;
            host.attach(key, state.ring)?;
            if let Some(owner) = mw_forge_ring::decode_owner(space.note()) {
                host.owners.insert(key, owner);
            }
            if !state.extensions.is_empty() {
                if state
                    .extensions
                    .iter()
                    .any(|line| line == super::ring::VACUUM_TAG)
                    && !host.owners.contains_key(&key)
                {
                    host.vacuum.insert(key);
                }
                host.extensions.insert(key, state.extensions);
            }
            if let Some(saved_p) = state.player {
                let align_ms = state.time_ms.unwrap_or(now_ms);
                let align_t = Time::from_ms(i64::try_from(align_ms).unwrap_or(i64::MAX));
                let placed = state
                    .ring
                    .placed_for(ring_shape_of(space), align_t)
                    .ok_or_else(|| format!("存档里 {} 号大环在 {align_ms} ms 姿态不可用", key.0))?;
                let mut rider = Rider::inside(key, placed);
                rider.set_external_gravity(saved_p.external_gravity);
                rider.set_substep_accum(saved_p.substep_accum);
                rider.set_constraint(saved_p.constraint);
                if state.migrated_from_legacy {
                    if let Some(recovery) =
                        legacy_ring_recovery(&state.ring, &saved_p.carried, align_ms)
                    {
                        rider.set_constraint(Some(recovery.tether));
                        host.notices.push(recovery.warning);
                    }
                }
                host.stash = Some(Stash {
                    inner: saved_p.carried,
                    shown: None,
                    on_ground: saved_p.on_ground,
                    crouching: saved_p.crouching,
                });
                host.rider = rider;
            }
        }
        host.works = fleet::Works::restored(spaces.iter().map(|(k, _)| k));
        (host.spaces, host.ledger) = (spaces, ledger);
        Ok(host)
    }

    /// 写本维度的附着空间，携带精确游戏时刻与维度标识。
    pub(crate) fn save(
        &mut self,
        store: &mut dyn StateStore,
        now_ms: u64,
        dim_id: &str,
    ) -> Result<(), String> {
        let Some(registry) = self.registry.clone() else {
            return Ok(());
        };
        crate::sky_towers::save(&self.towers, store)?;
        if let Some(yard) = &self.yard {
            yard.fleet.write_notes_at(&mut self.spaces, now_ms, dim_id);
        }
        let current = self.rider.current();
        for (&key, ring) in &self.rings {
            let inside = self.stash.filter(|_| current == Some(key));
            if let Some(space) = self.spaces.get_mut(key) {
                let player = inside.map(|s| {
                    let under = (s.inner.pos - glam::DVec3::Y * 0.05).floor().as_ivec3();
                    let mat_id = space.get(BlockPos::new(under.x, under.y, under.z));
                    let material = registry.def(mat_id).map(|d| d.name.clone());
                    SavedRingPlayer {
                        carried: s.inner,
                        on_ground: s.on_ground,
                        crouching: s.crouching,
                        frame: "ring".to_owned(),
                        material,
                        constraint: self.rider.constraint(),
                        external_gravity: self.rider.external_gravity(),
                        substep_accum: self.rider.substep_accum(),
                    }
                });
                let mut extensions = self.extensions.get(&key).cloned().unwrap_or_default();
                extensions.retain(|line| line != super::ring::VACUUM_TAG);
                if self.vacuum.contains(&key) {
                    extensions.push(super::ring::VACUUM_TAG.to_owned());
                }
                let mut note = encode_ring_state(&RingSaveState {
                    version: RING_NOTE_VERSION,
                    ring: *ring,
                    time_ms: Some(now_ms),
                    dim: Some(dim_id.to_owned()),
                    player,
                    extensions,
                    migrated_from_legacy: false,
                    unrecovered_fields: Vec::new(),
                });
                if let Some(owner) = self.owners.get(&key) {
                    note.extend(mw_forge_ring::encode_owner(*owner));
                }
                space.set_note(note);
            }
        }
        self.spaces
            .save(store, &mut self.ledger, registry.as_ref())
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    /// 取走读档恢复或旧档安全脱困产生的提示。
    pub(crate) fn take_notices(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notices)
    }

    /// 若玩家记录指向的空间不存在，区分合法拆除与缺失并记录提示；返回是否需要回退到普通世界。
    pub(crate) fn note_missing_space(&mut self, key: SpaceKey) -> bool {
        if self.spaces.get(key).is_none() && self.rider.current().is_none() {
            self.notices.push(if self.spaces.is_removed(key) {
                format!("上次站立的附着空间 #{} 已被拆除，已安全返回普通世界", key.0)
            } else {
                format!("上次站立的附着空间 #{} 缺失，已安全返回普通世界", key.0)
            });
            true
        } else {
            false
        }
    }

    /// 返回当前玩家所在空间的编号、参考系名与脚下材质标识（供 `player.motion` 快照）。
    pub(crate) fn motion_context(&self) -> (Option<u32>, &'static str, Option<String>) {
        let sp = self.rider.current();
        let frame = if let Some(k) = sp {
            if self.rings.contains_key(&k) {
                "ring"
            } else {
                "vehicle"
            }
        } else {
            "overworld"
        };
        let mat = sp.and_then(|_| self.stash.and_then(|st| self.material_under(st.inner.pos)));
        (sp.map(|k| k.0), frame, mat)
    }

    /// 当前玩家在附着空间内脚下材质标识。
    pub(crate) fn material_under(&self, feet: glam::DVec3) -> Option<String> {
        let reg = self.registry.as_ref()?;
        let key = self.rider.current()?;
        let space = self.spaces.get(key)?;
        let under = (feet - glam::DVec3::Y * 0.05).floor().as_ivec3();
        let id = space.get(BlockPos::new(under.x, under.y, under.z));
        reg.def(id).map(|d| d.name.clone())
    }
}
