//! 工业状态里的管线：世界事件触发重建，货物随工厂时钟搬运。

use crate::conduits::Conduits;
use crate::containers::Containers;
use crate::fluid_pipes::FluidPipes;
use crate::industry::Industry;
use crate::pipes::Pipes;
use mw_machine::Dropped;
use mw_world::{World, WorldEvent};

impl Industry {
    /// 处理本帧的世界事件和标签变化，必要时重建管线。必须在 [`Industry::apply`] 之后调用，
    /// 这样新放下的机器已经有编号。返回退不回源机器的在途货物，交给玩家背包。
    pub fn run_pipes(
        &mut self,
        world: &World,
        conduits: &mut Conduits,
        containers: &mut Containers,
        events: &[WorldEvent],
    ) -> Vec<Dropped> {
        self.pipes.note(world, conduits, events);
        self.fluid_pipes.note(world, conduits, events);
        if conduits.take_changed() {
            self.pipes.mark_dirty();
            self.fluid_pipes.mark_dirty();
        }
        let mut back = self
            .pipes
            .rebuild(world, conduits, &self.shop.factory, containers);
        back.extend(
            self.fluid_pipes
                .rebuild(world, conduits, &self.shop.factory, containers),
        );
        back
    }

    /// 一帧的世界事件：先让机器入账，再重建管线，两边的还物合在一起返回。
    pub fn apply_with_pipes(
        &mut self,
        world: &World,
        conduits: &mut Conduits,
        containers: &mut Containers,
        events: &[WorldEvent],
    ) -> Vec<Dropped> {
        let mut drops = self.apply(world, events);
        drops.extend(self.run_pipes(world, conduits, containers, events));
        drops
    }

    /// 流体管状态，测试和界面读。
    pub fn fluid_pipes(&self) -> &FluidPipes {
        &self.fluid_pipes
    }

    /// 管线状态，测试和界面读。
    pub fn pipes(&self) -> &Pipes {
        &self.pipes
    }
}
