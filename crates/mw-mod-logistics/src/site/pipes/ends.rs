//! 管线两端的端点判定：机器和箱子。

use super::*;

/// 机器和箱子都是端点，箱子是容器：从箱子流向机器。
pub(super) struct WorldEnds<'a, C> {
    pub(super) factory: &'a Factory,
    pub(super) chests: &'a C,
    pub(super) world: &'a World,
}

impl<C: ChestAccess> Ends for WorldEnds<'_, C> {
    fn is_endpoint(&self, p: BlockPos) -> bool {
        self.factory.machines.machine_at(p).is_some() || self.is_container(p)
    }

    fn is_container(&self, p: BlockPos) -> bool {
        self.chests.is_chest_block(self.world, p)
    }
}

impl Pipes {
    /// 一端的身份和存储句柄。`source` 为真时机器取货按物品表，否则只收货。
    pub(super) fn open_end<C: ChestAccess>(
        &self,
        factory: &Factory,
        chests: &mut C,
        world: &World,
        pos: BlockPos,
        device: BlockPos,
        source: bool,
    ) -> Option<(End, Shared<dyn ItemStore>)> {
        if let Some(id) = factory.machines.machine_at(pos) {
            let end = if source { self.item_count } else { 0 };
            let side = mw_machine::face_toward(pos, device);
            return Some((End::Machine(id), factory.sided_face(id, end, side)?));
        }
        let (identity, store) = crate::site::endpoint::open(chests, world, pos, device)?;
        Some((End::Chest(pos, identity), store))
    }
}

/// 原来接着的那只箱子还在。宿主可能一直留着拆掉的箱子的句柄，所以也看方块；区块没载入时当它还在。
pub(super) fn chest_stands<C: ChestAccess>(
    chests: &C,
    world: &World,
    pos: BlockPos,
    id: usize,
) -> bool {
    let block = mw_world::BlockAccess::block(world, pos);
    chests.chest_identity(pos) == Some(id) && (block.is_none() || chests.is_chest_block(world, pos))
}

/// 一条旧线拆掉时把在途货物退回源端；源端已经拆掉时存储没人认领，货物交给调用方。
pub(super) fn give_back<C: ChestAccess>(
    world: &World,
    factory: &Factory,
    chests: &C,
    run: &Run,
    link: &mut ItemLink,
    back: &mut Vec<Dropped>,
) {
    let alive = match run.ends.0 {
        End::Chest(pos, id) => chest_stands(chests, world, pos, id),
        End::Machine(id) => factory.machines.machine_at(run.chain.source) == Some(id),
    };
    for stack in link.line.drain() {
        let taken = if alive {
            link.src
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .give(stack)
        } else {
            0
        };
        if taken < stack.count {
            back.push(Dropped {
                pos: run.chain.source,
                items: vec![(stack.item, stack.count - taken)],
                fluids: Vec::new(),
            });
        }
    }
}
