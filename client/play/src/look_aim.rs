//! 准星对着的到底是什么：掉落物、生物、流体、主世界的方块，还是载具和转动结构上的方块。
//!
//! 外壳只管问这一处，各种目标谁挡在前面在这里决定。

use crate::bucket_use::first_fluid_within;
use crate::dropped::item_def;
use crate::game::VoxelGame;
use crate::look_info::{compose, readable_name, LookInfo};
use mw_player::Hit;
use mw_world::{BlockPos, BlockRegistry, MiningTool};

impl VoxelGame {
    /// 离眼睛最近的那个目标的信息卡；`hit` 是本帧主世界里瞄准的方块。什么都没对着返回 `None`。
    ///
    /// 视线取玩家自己的眼睛（站在载具上时换到主世界坐标），第三人称也按它算。
    pub fn look_aimed(
        &mut self,
        hit: Option<Hit>,
        expand: bool,
        held: Option<MiningTool>,
    ) -> Option<LookInfo> {
        let (eye, way) = self.gaze();
        // 生物与掉落物的位置仍是单精度；流体格按双精度找。
        let (far, eye, dir) = (eye.to_array(), eye.as_vec3().to_array(), way.to_array());
        let aboard = self.aimed_space_block();
        let block_at = hit
            .map(|h| h.distance)
            .into_iter()
            .chain(aboard.map(|(_, d)| d))
            .reduce(f32::min);
        let limit = block_at.unwrap_or(self.player().cfg.reach);
        if let Some(info) = self.look_actor(eye, dir, limit, expand) {
            let near = self
                .hit_actor(eye, dir, limit)
                .map_or(limit, |a| a.distance);
            return self.look_drop(eye, dir, near, expand).or(Some(info));
        }
        if let Some(info) = self.look_drop(eye, dir, block_at.unwrap_or(6.0), expand) {
            return Some(info);
        }
        if let Some(info) = self.look_fluid(far, dir, limit) {
            return Some(info);
        }
        match aboard {
            // 载具上的格子比主世界里的那格近时才轮到它。
            Some((block, d)) if hit.is_none_or(|h| d <= h.distance) => {
                self.look_block(block, expand, held)
            }
            _ => self.look_info_held(hit, expand, held),
        }
    }

    /// 视线先碰到的水或熔岩。眼睛泡在流体里时不提，否则水下什么都看不到了。
    fn look_fluid(&self, eye: [f64; 3], dir: [f32; 3], reach: f32) -> Option<LookInfo> {
        let [x, y, z] = glam::DVec3::from(eye).floor().as_ivec3().to_array();
        let here = self.block(BlockPos::new(x, y, z))?;
        if self.registry().fluid(here).is_some() {
            return None;
        }
        let (pos, _) = first_fluid_within(self, eye, dir, reach)?;
        let block = self.block(pos)?;
        let name = self.registry().def(block)?.name.clone();
        // 流动的各级和源头算同一种。
        let id = name.split("_flow").next().unwrap_or(&name);
        Some(fluid_card(id))
    }

    /// 底座自己认得的生物与载具的名字。
    pub(crate) fn actor_title(&self, kind: &str) -> Option<String> {
        #[cfg(feature = "husbandry")]
        if let Some(name) = crate::packs::husbandry_data::display_name(kind) {
            return Some(name);
        }
        let key = match kind {
            mw_village::VILLAGER_KIND => "play.look.actor.villager",
            mw_transport::MOUNT_KIND => "play.look.actor.mount",
            mw_crew::DRONE_KIND => "play.look.actor.crew_drone",
            mw_crew::TRUCK_KIND => "play.look.actor.crew_truck",
            crate::actors::WANDERER_KIND => "play.look.actor.wanderer",
            _ => {
                let items = &self.dim.simulation.state().base.items;
                let item = items.id(mw_transport::item_of(kind)?)?;
                return item_def(items, item.0).map(crate::i18n::item_def_name);
            }
        };
        Some(crate::i18n::tr(key))
    }
}

/// 流体只有名字和来源两行。
pub(crate) fn fluid_card(id: &str) -> LookInfo {
    let short = id.split(':').next_back().unwrap_or(id);
    let key = format!("play.fluid.{short}");
    let name = crate::i18n::tr(&key);
    let name = if name == key { readable_name(id) } else { name };
    compose(name, None, id, Vec::new(), false)
}
