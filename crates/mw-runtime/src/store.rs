//! 组件存储只维护索引和值。所有者负责把实体代次和相应的组件写入同一份存档域。

mod actors;
mod actors_codec;
mod actors_motion;
mod actors_step;
mod blocks;
mod entities;

pub use actors::*;
pub use blocks::{BlockPos, BlockStore, ChunkPos};
pub use entities::{Entities, Entity, EntityStore};

/// 模块注册组件时选择的索引方式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreKind {
    /// 按实体索引和代次查询。
    ByEntity,
    /// 按方块位置查询，同一区块的值连续存放。
    ByBlock,
}

/// 一个组件类型的存储。由登记它的模块维护生命周期。
#[derive(Clone, Debug)]
pub enum ComponentStore<C> {
    /// 实体组件稀疏集。
    ByEntity(EntityStore<C>),
    /// 以区块为桶的方块组件。
    ByBlock(BlockStore<C>),
}

impl<C> ComponentStore<C> {
    /// 建立空索引，无需组件提供默认值。
    pub fn new(kind: StoreKind) -> Self {
        match kind {
            StoreKind::ByEntity => Self::ByEntity(EntityStore::default()),
            StoreKind::ByBlock => Self::ByBlock(BlockStore::default()),
        }
    }
}
