//! 实体编号由共享的实体表发放，各组件稀疏集独立检查存活代次。

use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// 同一实体表内的句柄。复用已释放的槽位时，代次必定变化。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Entity {
    /// 实体表中的槽位。
    pub index: u32,
    /// 该槽位当前的代次。
    pub gen: u32,
}

/// 同一世界的多个组件类型应共用同一张实体表。
/// 总是优先复用最小的空闲编号，读档时只需保存各槽的代次和存活状态。
#[derive(Default, Clone, Debug)]
pub struct Entities {
    slots: Vec<(u32, bool)>,
    free: BinaryHeap<Reverse<u32>>,
}

impl Entities {
    /// 发放一个新实体。编号耗尽时返回 `None`。
    pub fn spawn(&mut self) -> Option<Entity> {
        if let Some(Reverse(index)) = self.free.pop() {
            let slot = &mut self.slots[index as usize];
            slot.0 += 1;
            slot.1 = true;
            return Some(Entity { index, gen: slot.0 });
        }
        let index = u32::try_from(self.slots.len()).ok()?;
        self.slots.push((0, true));
        Some(Entity { index, gen: 0 })
    }

    /// 仅当槽位存活且代次相符时返回真。
    pub fn contains(&self, entity: Entity) -> bool {
        self.slots.get(entity.index as usize) == Some(&(entity.gen, true))
    }

    /// 立即使旧句柄在各组件表上失效。代次达到上限的槽位永久退役。
    pub fn despawn(&mut self, entity: Entity) -> bool {
        if !self.contains(entity) {
            return false;
        }
        self.slots[entity.index as usize].1 = false;
        if entity.gen != u32::MAX {
            self.free.push(Reverse(entity.index));
        }
        true
    }

    /// 按槽位顺序返回所有代次和存活标记，含空闲和退役槽位。
    pub fn slots(&self) -> &[(u32, bool)] {
        &self.slots
    }

    /// 从存档重建实体表，槽位数超出编号范围时返回 `None`。
    pub fn from_slots(slots: Vec<(u32, bool)>) -> Option<Self> {
        let mut free = BinaryHeap::new();
        for (index, &(generation, alive)) in slots.iter().enumerate() {
            let index = u32::try_from(index).ok()?;
            if !alive && generation != u32::MAX {
                free.push(Reverse(index));
            }
        }
        Some(Self { slots, free })
    }
}

/// 按实体下标直接定位，值在稠密数组中连续存放。所有访问都要传入所属实体表。
/// 实体销毁后旧组件不可见，复用该槽位时自动替换，也可显式调用 [Self::prune] 释放。
#[derive(Clone, Debug)]
pub struct EntityStore<C> {
    sparse: Vec<usize>,
    dense: Vec<(Entity, C)>,
}

impl<C> Default for EntityStore<C> {
    fn default() -> Self {
        Self {
            sparse: Vec::new(),
            dense: Vec::new(),
        }
    }
}

const VACANT: usize = usize::MAX;

impl<C> EntityStore<C> {
    fn locate(&self, entities: &Entities, entity: Entity) -> Option<usize> {
        let i = *self.sparse.get(entity.index as usize)?;
        (self.dense.get(i)?.0 == entity && entities.contains(entity)).then_some(i)
    }

    /// 设置一个存活实体的组件，返回同代次旧值。实体已失效时原样退还传入值。
    pub fn insert(
        &mut self,
        entities: &Entities,
        entity: Entity,
        value: C,
    ) -> Result<Option<C>, C> {
        if !entities.contains(entity) {
            return Err(value);
        }
        let index = entity.index as usize;
        if index >= self.sparse.len() {
            self.sparse.resize(index + 1, VACANT);
        }
        let i = &mut self.sparse[index];
        if *i == VACANT {
            *i = self.dense.len();
            self.dense.push((entity, value));
            return Ok(None);
        }
        let (old, prev) = std::mem::replace(&mut self.dense[*i], (entity, value));
        Ok((old == entity).then_some(prev))
    }

    /// 查找该实体的组件。
    pub fn get(&self, entities: &Entities, entity: Entity) -> Option<&C> {
        let i = self.locate(entities, entity)?;
        Some(&self.dense[i].1)
    }

    /// 可写地借用该实体的组件。
    pub fn get_mut(&mut self, entities: &Entities, entity: Entity) -> Option<&mut C> {
        let i = self.locate(entities, entity)?;
        Some(&mut self.dense[i].1)
    }

    fn detach(&mut self, i: usize) -> C {
        let (removed, value) = self.dense.swap_remove(i);
        self.sparse[removed.index as usize] = VACANT;
        if let Some((moved, _)) = self.dense.get(i) {
            self.sparse[moved.index as usize] = i;
        }
        value
    }

    /// 取走组件，不影响该实体在其他组件表里的值。
    pub fn remove(&mut self, entities: &Entities, entity: Entity) -> Option<C> {
        let i = self.locate(entities, entity)?;
        Some(self.detach(i))
    }

    /// 释放已销毁实体残留的组件，返回释放个数。
    pub fn prune(&mut self, entities: &Entities) -> usize {
        let before = self.dense.len();
        for i in (0..before).rev() {
            if !entities.contains(self.dense[i].0) {
                self.detach(i);
            }
        }
        before - self.dense.len()
    }

    /// 按实体编号升序访问，供存档、摘要或有顺序要求的资源竞争使用。
    pub fn ordered<'a>(&'a self, entities: &'a Entities) -> impl Iterator<Item = (Entity, &'a C)> {
        self.sparse.iter().filter_map(|&i| {
            let (entity, component) = self.dense.get(i)?;
            entities.contains(*entity).then_some((*entity, component))
        })
    }

    /// 按稠密数组顺序更新互不影响的组件。移除元素会改变此顺序。
    pub fn dense_mut<'a>(
        &'a mut self,
        entities: &'a Entities,
    ) -> impl Iterator<Item = (Entity, &'a mut C)> {
        self.dense.iter_mut().filter_map(|(entity, component)| {
            entities.contains(*entity).then_some((*entity, component))
        })
    }
}
