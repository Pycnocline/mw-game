//! 换维入口：`/dim`、重生与玩法包的跨维通道共用的落点规则。
//!
//! 对应 `docs/design/foundation/dimensions.md` 第 6 节。底座只提供扩展点 [`DimensionRegistry`]
//! （玩法包登记维度定义）与 [`DimensionTransfer`]（换到哪个维度、落在哪里），不含任何换维玩法。
//! 没有登记的维度按“主维度的生成器钉选加派生种子”的默认定义创建，供管理员命令与测试使用。
//!
//! 每个维度记着玩家上次离开时的位置；换回来优先落在那里，没有就落在该维度的出生点，
//! 出生点未定义时在目标维度里搜索一处能站稳的地面（见 `dimension_landing.rs`）。

use crate::dimension_landing::Search;
use crate::game::VoxelGame;
use glam::{DVec3, Vec3};
use mw_worldgen::dimension::{DimensionDef, DimensionId};
use std::collections::BTreeMap;

/// 换维后的落点。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Landing {
    /// 上次离开该维度的位置；没去过就按 [`Landing::Spawn`]。
    Remembered,
    /// 该维度的出生点：主维度是世界出生点，额外维度是定义里的出生点，没有则搜索安全地面。
    Spawn,
    /// 指定脚底位置（目的地区块没载入时等它载入，卡在方块里会抬出来）。
    At(DVec3),
}

/// 跨维通道的一次请求：去哪个维度、落在哪里。
#[derive(Clone, Debug, PartialEq)]
pub struct DimensionTransfer {
    pub target: DimensionId,
    pub landing: Landing,
}

/// 玩法包登记的维度定义。底座自己不登记任何额外维度。
#[derive(Clone, Debug, Default)]
pub struct DimensionRegistry {
    defs: BTreeMap<DimensionId, DimensionDef>,
}

impl DimensionRegistry {
    /// 登记一个定义；主维度与重复登记被拒绝。
    pub fn register(&mut self, def: DimensionDef) -> Result<(), String> {
        if def.id.is_main() || self.defs.contains_key(&def.id) {
            return Err(format!("维度已存在：{}", def.id.as_str()));
        }
        self.defs.insert(def.id.clone(), def);
        Ok(())
    }

    pub fn get(&self, id: &DimensionId) -> Option<&DimensionDef> {
        self.defs.get(id)
    }

    pub fn ids(&self) -> impl Iterator<Item = &DimensionId> {
        self.defs.keys()
    }
}

/// 一次换维的结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arrival {
    pub dimension: DimensionId,
    /// 这次顺带新建了该维度。
    pub created: bool,
    /// 玩家本来就在这个维度，没有移动。
    pub stayed: bool,
    /// 落在上次离开的位置。
    pub remembered: bool,
}

/// 换维相关的宿主状态：登记表、各维度的上次位置、落点搜索与待移除的网格。
#[derive(Default)]
pub(crate) struct Travel {
    pub registry: DimensionRegistry,
    /// 玩家上次离开各维度时的脚底位置。
    pub last: BTreeMap<DimensionId, [f64; 3]>,
    pub search: Option<Search>,
    /// 换走的实例在渲染器上的网格键，下一帧并入 `FrameOutput::removed`。
    pub stale: Vec<[i32; 3]>,
    /// 换走的实例在渲染器上的附着空间，下一帧撤下。
    pub stale_spaces: Vec<mw_scene::voxel::SpaceId>,
}

/// 解析命令里的维度名。没写命名空间时按 `base:` 补上；大小写不敏感。
pub fn parse_dimension_name(text: &str) -> Result<DimensionId, String> {
    let t = text.trim().to_lowercase();
    if t.contains(':') {
        DimensionId::parse(&t)
    } else {
        DimensionId::parse(&format!("base:{t}"))
    }
}

impl VoxelGame {
    /// 登记一个维度定义，供之后 [`Self::travel`] 创建。只是登记，不创建实例。
    pub fn register_dimension(&mut self, def: DimensionDef) -> Result<(), String> {
        if self.dims.contains(&def.id) {
            return Err(format!("维度已存在：{}", def.id.as_str()));
        }
        self.dims.travel.registry.register(def)
    }

    /// 创建 `id` 用的定义：登记过的用登记的，否则是主维度的生成器钉选加无出生点。
    pub fn dimension_def(&self, id: &DimensionId) -> DimensionDef {
        let reg = &self.dims.travel.registry;
        reg.get(id).cloned().unwrap_or_else(|| DimensionDef {
            id: id.clone(),
            pin: self.generator.clone(),
            spawn: None,
        })
    }

    /// 可去的维度：已建的加已登记尚未建的，主维度在前。
    pub fn known_dimensions(&self) -> Vec<DimensionId> {
        let mut ids = self.dimension_ids();
        ids.extend(
            self.dims
                .travel
                .registry
                .ids()
                .filter(|id| !self.dims.contains(id))
                .cloned(),
        );
        ids.sort_by_key(|id| (!id.is_main(), id.clone()));
        ids
    }

    /// 玩家上次离开 `id` 时的脚底位置。
    pub fn last_position(&self, id: &DimensionId) -> Option<DVec3> {
        self.dims.travel.last.get(id).map(|p| DVec3::from(*p))
    }

    /// 管理员命令 `/dim <名>`：按名换维，没有就先创建。
    pub fn dim_command(&mut self, name: &str) -> Result<Arrival, String> {
        let target = parse_dimension_name(name)?;
        self.travel(DimensionTransfer {
            target,
            landing: Landing::Remembered,
        })
    }

    /// 玩家换到 `t.target`，必要时先按登记或默认定义创建。失败时玩家留在原维度。
    pub fn travel(&mut self, t: DimensionTransfer) -> Result<Arrival, String> {
        let created = !self.dims.contains(&t.target);
        if created {
            self.create_dimension(self.dimension_def(&t.target))?;
        }
        let remembered = self.go_to(&t.target, t.landing)?;
        Ok(Arrival {
            stayed: remembered.is_none(),
            remembered: remembered == Some(true),
            dimension: t.target,
            created,
        })
    }

    /// 记下离开处、换维、按落点安置玩家。同一维度内只处理 `At`。
    /// 返回 `None` 表示没动，`Some(是否落在记忆位置)`。
    pub(crate) fn go_to(
        &mut self,
        id: &DimensionId,
        landing: Landing,
    ) -> Result<Option<bool>, String> {
        if id == self.dims.active() {
            if let Landing::At(p) = landing {
                self.teleport(p);
            }
            return Ok(None);
        }
        let from = self.dims.active().clone();
        let at = self.player.body.pos.to_array();
        // 落点搜索中玩家停在探测点上，那不是真实位置，不记。
        let searching = self.dims.travel.search.is_some();
        self.settle_flames();
        let craft = self.dim.casting.clone();
        let coins = self.dim.village.coins;
        self.switch_dimension(id)?;
        // 手艺记在人身上，跟着去新维度。
        self.dim.casting.learn_from(&craft);
        self.dim.village.coins = coins;
        if !searching {
            self.dims.travel.last.insert(from, at);
        }
        let remembered = self.last_position(id);
        let spot = match landing {
            Landing::At(p) => Some((p, false)),
            Landing::Remembered => remembered.map(|p| (p, true)),
            Landing::Spawn => None,
        };
        match spot {
            Some((p, mem)) => {
                self.teleport(p);
                Ok(Some(mem))
            }
            None => {
                self.land_at_spawn(id);
                Ok(Some(false))
            }
        }
    }

    fn land_at_spawn(&mut self, id: &DimensionId) {
        if id.is_main() {
            return self.teleport(self.admin.spawn);
        }
        let spawn = self
            .dims
            .defs()
            .iter()
            .find(|d| d.id == *id)
            .and_then(|d| d.spawn);
        match spawn {
            Some([x, y, z]) => {
                self.teleport(Vec3::new(x as f32 + 0.5, y as f32 + 1.0, z as f32 + 0.5))
            }
            None => self.begin_landing(),
        }
    }

    /// 换维后玩家是否还在等落点：落点搜索没完，或传送在等区块载入。
    pub fn arriving(&self) -> bool {
        self.dims.travel.search.is_some() || self.teleporting()
    }

    /// 取走换维时撤下的旧网格键，并入本帧要移除的列表。
    pub(crate) fn take_stale_meshes(&mut self, mut removed: Vec<[i32; 3]>) -> Vec<[i32; 3]> {
        let mut stale = std::mem::take(&mut self.dims.travel.stale);
        stale.append(&mut removed);
        stale
    }
}
