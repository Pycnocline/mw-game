//! 额外维度的存档与读档：与主维度、玩家记录同一批次、同一代清单原子提交。
//!
//! 维度表（各维度的生成器钉选与出生点）与玩家所在维度都写进世界元数据记录，
//! 随同一次批次提交：`dimensions`、`dim.<FileSlug>.*` 由 [`mw_worldgen::dimension::write_table`] 写，
//! 玩家所在维度写 `player.dimension`（只有不在主维度时才有，与玩家位置 `player` 记录相邻）。
//! 只有主维度的世界不碰这些记录，字节与旧版相同。

mod state_domains;

use crate::dimension::DimensionInstance;
use crate::dimension::DimensionTable;
use crate::dimension_records::PlayerDims;
use crate::game::VoxelGame;
use crate::saving_meta::SaveNotice;
use mw_save::{ChunkStore, DirStore, StateStore};
use mw_worldgen::dimension::{read_table, write_table, DimensionDef, DimensionId};
use mw_worldgen::versioning::GeneratorPin;

/// 玩家所在维度的元数据记录键。
pub const PLAYER_DIMENSION: &str = "player.dimension";

/// 容器域已编码的字节，编码通过后才取走脏区块或写任何域。
pub(crate) struct Encoded {
    disposals: Option<Vec<u8>>,
    locks: Option<Vec<u8>>,
    chests: Vec<(mw_world::BlockPos, Vec<u8>)>,
    furnaces: Vec<u8>,
}

impl DimensionInstance {
    pub(crate) fn encode_containers(&self) -> Result<Encoded, String> {
        let base = &self.simulation.state().base;
        crate::container_migration::validate_positions(&base.chests, &base.furnaces)?;
        Ok(Encoded {
            disposals: (!base.disposals.is_empty())
                .then(|| base.disposals.encode())
                .transpose()?,
            locks: (!base.locks.is_empty())
                .then(|| base.locks.encode())
                .transpose()?,
            chests: crate::chests_save::records(&base.chests)?,
            furnaces: crate::furnaces_save::encode(&base.furnaces, &base.items)?,
        })
    }

    /// 把本实例的状态域写进 `store` 当前作用域（主维度或某个额外维度），返回失败说明。
    pub(crate) fn write_domains(
        &mut self,
        store: &mut dyn StateStore,
        enc: &Encoded,
    ) -> Vec<String> {
        for (key, records) in [
            (mw_mod_containers::disposal::DISPOSAL_STATE, &enc.disposals),
            (mw_mod_containers::LOCKS_STATE, &enc.locks),
        ] {
            let result = match records {
                Some(bytes) => store.write_state(key, bytes),
                None => store.remove_state(key),
            };
            if let Err(e) = result {
                return vec![format!("{key}：{e}")];
            }
        }
        if let Err(e) = mw_save::paged_entries::write_records(
            store,
            "chests",
            crate::chests_save::VERSION,
            &enc.chests,
            &mut self.chest_pages,
        ) {
            return vec![format!("chests：{e}")];
        }
        if let Err(e) = store.write_state("furnaces", &enc.furnaces) {
            return vec![format!("furnaces：{e}")];
        }
        let mut problems = self.simulation.save(store);
        if let Err(e) = self.actors.save(store) {
            problems.push(format!("{}：{e}", crate::actors_save::ACTORS_DOMAIN));
        }
        if let Err(e) = crate::area_tool::save(&self.area, store) {
            problems.push(format!("{}：{e}", crate::area_tool::AREA_DOMAIN));
        }
        if let Err(e) = crate::casting::save(&self.casting, store) {
            problems.push(format!("{}：{e}", mw_casting::DOMAIN));
        }
        if let Err(e) = crate::voyage::save(&self.voyage, store) {
            problems.push(format!("{}：{e}", mw_voyage::station::DOMAIN));
        }
        if let Err(e) = crate::village::save(&self.village, store) {
            problems.push(format!("{}：{e}", mw_village::DOMAIN));
        }
        if let Err(e) = self.circuit.save(store) {
            problems.push(format!("{}：{e}", mw_circuit::DOMAIN));
        }
        if let Err(e) = self
            .spaces
            .save(store, self.simulation.now_ms(), &self.dim_id)
        {
            problems.push(format!("{}：{e}", mw_space_store::DOMAIN));
        }
        if let Err(e) = self.works.save(store) {
            problems.push(format!("works：{e}"));
        }
        if let Err(e) = self.physics.save(store) {
            problems.push(format!("{}：{e}", crate::physics_host::PHYSICS_DOMAIN));
        }
        if let Err(e) = crate::load_tickets::save(&self.tickets, store) {
            problems.push(format!("{}：{e}", mw_world::LOAD_TICKETS_DOMAIN));
        }
        problems
    }
}

/// 主维度定义在前，额外维度按创建顺序。
pub(crate) fn full_table(
    pin: &GeneratorPin,
    spawn: Option<[i64; 3]>,
    extra: &[DimensionDef],
) -> Vec<DimensionDef> {
    let main = DimensionDef {
        id: DimensionId::main(),
        pin: pin.clone(),
        spawn,
    };
    std::iter::once(main).chain(extra.iter().cloned()).collect()
}

/// 把维度表与玩家所在维度写进元数据记录。
pub(crate) fn write_records(
    store: &mut DirStore,
    pin: &GeneratorPin,
    extra: &[DimensionDef],
    active: &DimensionId,
    player: &PlayerDims<'_>,
) -> Result<(), String> {
    let table = full_table(pin, store.meta().spawn, extra);
    let mut result = Ok(());
    let wrote = store.update_meta(|m| {
        result = write_table(&mut m.records, &table).map(|_| ());
        if active.is_main() {
            m.records.remove(PLAYER_DIMENSION);
        } else {
            m.records
                .insert(PLAYER_DIMENSION.into(), active.as_str().into());
        }
        crate::dimension_records::write(m, active, player);
    });
    result?;
    wrote.map_err(|e| e.to_string())
}

/// 在批次里写全部停放维度：维度表与玩家所在维度、脏区块、状态域，各落在自己的命名空间。
pub(crate) fn write_parked(
    store: &mut DirStore,
    dims: &mut DimensionTable,
    pin: &GeneratorPin,
    active: &DimensionId,
    respawn: &DimensionId,
    encoded: &[(String, Encoded)],
) -> Vec<String> {
    let mut problems = Vec::new();
    let player = PlayerDims {
        respawn,
        last: &dims.travel.last,
    };
    if let Err(e) = write_records(store, pin, dims.defs(), active, &player) {
        problems.push(format!("维度表：{e}"));
    }
    for ((slug, enc), (_, inst)) in encoded.iter().zip(dims.parked_mut()) {
        store.in_dimension(slug, |s| {
            for (p, c) in inst.streamer.take_modified() {
                s.put(p, &c);
            }
            problems.extend(inst.write_domains(s, enc));
        });
    }
    problems
}

impl VoxelGame {
    /// 多维世界的存档：全部维度同一时刻、同一批次落盘。主维度实例先放回宿主字段，
    /// 玩家实际所在的维度记进元数据，存完再切回去。
    pub(crate) fn save_multi(&mut self, durable: bool) -> Result<(), String> {
        self.catch_up_parked(None);
        let active = self.dims.active().clone();
        self.dims.switch_to(&DimensionId::main(), &mut self.dim)?;
        let result = self.save_main_view(durable, Some(&active));
        let back = self.dims.switch_to(&active, &mut self.dim);
        result.and(back)
    }

    /// 读档后恢复存档里的额外维度，见 [`Self::restore_dimensions`]。
    pub(crate) fn with_dimensions(mut self) -> Result<Self, String> {
        self.restore_dimensions()?;
        Ok(self)
    }

    /// 全部停放，追平全局时钟，再切到玩家离开时所在的维度。
    fn restore_dimensions(&mut self) -> Result<(), String> {
        let Some(saving) = self.saving.as_ref() else {
            return Ok(());
        };
        let meta = saving.with_store(|s| s.meta().clone());
        let mut table = read_table(&meta.records, meta.spawn)?;
        table.remove(0);
        if table.is_empty() {
            return Ok(());
        }
        let maker = self.dims.maker().ok_or("没有造维度的材料")?;
        let mut built = Vec::new();
        for def in table {
            let inst = maker
                .build(&self.registry, self.saving.as_ref(), &def)
                .map_err(|e| format!("读取维度 {} 失败：{e}", def.id.as_str()))?;
            built.push((def, inst));
        }
        for (def, inst) in built {
            self.dims.register(def, inst)?;
        }
        self.catch_up_parked(None);
        self.restore_player_dims(&meta);
        let Some(text) = meta.records.get(PLAYER_DIMENSION) else {
            return Ok(());
        };
        match DimensionId::parse(text) {
            Ok(id) if self.dims.contains(&id) => self.switch_dimension(&id),
            _ => {
                // 记录指向的维度不存在：回到主维度，并告知玩家。
                let note = format!("records.{PLAYER_DIMENSION} = {text:?}");
                if let Some(s) = self.saving.as_mut() {
                    s.pending.push(SaveNotice::ReadProblem(note));
                }
                Ok(())
            }
        }
    }
}
