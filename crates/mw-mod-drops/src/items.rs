//! 物品登记表与宿主地形的接入：稳定键与运行期编号互转。

use crate::space::SpaceResolver;
use crate::DropsSystem;
use mw_drops::Field;
use mw_items::{DataId, ItemData, ItemId, ItemRegistry};
use mw_runtime::action::ResKey;
use std::sync::Arc;

impl DropsSystem {
    /// 接入本世界的物品表，之后存档为 v2（稳定键加完整数据），堆叠上限取自物品表。
    /// 未接入时保持 v1 行为与字节。
    pub fn with_items(mut self, items: Arc<ItemRegistry>) -> Self {
        self.items = Some(items);
        self
    }

    /// 由宿主给出的地形与水流，取代默认的平地。
    pub fn with_field(mut self, field: Arc<dyn Field + Send + Sync>) -> Self {
        self.field = Some(field);
        self
    }

    /// 就地设置普通世界地形与水流碰撞场。
    pub fn set_field(&mut self, field: Arc<dyn Field + Send + Sync>) {
        self.field = Some(field);
    }

    /// 是否已接入宿主提供的真实碰撞场（未接入时回退到 `FlatField`）。
    pub fn has_field(&self) -> bool {
        self.field.is_some()
    }

    /// 接入附着空间碰撞场与参考系环境解析器。
    pub fn with_space_resolver(mut self, resolver: Arc<dyn SpaceResolver>) -> Self {
        self.space_resolver = Some(resolver);
        self
    }

    /// 就地设置附着空间解析器。
    pub fn set_space_resolver(&mut self, resolver: Arc<dyn SpaceResolver>) {
        self.space_resolver = Some(resolver);
    }

    /// 已接入的物品表。
    pub fn items(&self) -> Option<&Arc<ItemRegistry>> {
        self.items.as_ref()
    }

    /// 域修订：每次成功提交加一，不落盘。宿主若以世界修订为准，应在自己的视图里覆盖。
    pub fn rev(&self) -> u64 {
        self.rev
    }

    /// 复制配置（物品表、地形、空间解析器、地面高度、堆叠上限），不带掉落物与事件。
    pub(crate) fn clone_config(&self) -> DropsSystem {
        DropsSystem {
            items: self.items.clone(),
            field: self.field.clone(),
            space_resolver: self.space_resolver.clone(),
            sim_gate: self.sim_gate.clone(),
            fixed: self.fixed,
            ground_y: self.ground_y,
            max_stack: self.max_stack,
            ..DropsSystem::empty()
        }
    }

    pub(crate) fn max_stack_of(&self, item: u32) -> u32 {
        match &self.items {
            Some(r) if (item as usize) < r.len() => r.max_stack(ItemId(item)),
            _ => self.max_stack,
        }
    }

    /// 编号与数据号还原为稳定键。数据号 0 为没有数据。
    pub(crate) fn key_of(&self, item: u32, data: u32) -> Option<ResKey> {
        let r = self.items.as_ref()?;
        if item as usize >= r.len() {
            return None;
        }
        let data = match data {
            0 => Vec::new(),
            n => r
                .try_item_data(DataId(n - 1))?
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        };
        Some(ResKey::new(r.get(ItemId(item)).key.clone(), data))
    }

    /// 稳定键转为（物品编号，数据号），物品未登记为 `None`。数据按内容登记，相同内容同号。
    pub(crate) fn stack_of(&self, key: &ResKey) -> Option<(u32, u32)> {
        let r = self.items.as_ref()?;
        let item = r.id(&key.item)?.0;
        let data: ItemData = key.data.iter().cloned().collect();
        Some((item, r.intern_data(data).map_or(0, |d| d.0 + 1)))
    }
}
