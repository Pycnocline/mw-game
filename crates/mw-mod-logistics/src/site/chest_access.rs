//! 管网与面件向宿主要箱子的接口。

use mw_logistics::client::Shared;
use mw_logistics::store::ItemStore;
use mw_world::{BlockId, BlockPos, World};

/// 按坐标打开一座设备的存储句柄。
pub type DeviceOpen = Box<dyn FnMut(BlockPos) -> Shared<dyn ItemStore> + Send + Sync>;

/// 管网访问箱子端点的最小接口，让底座箱子不必依赖物流库的 `Containers`。
/// 管网访问箱子端点的最小接口，让底座箱子不必依赖物流库的 `Containers`。
pub trait ChestAccess {
    /// 宿主可在首次加载吸物箱时建立库存句柄。它不作为管线端点。
    fn vacuum_chest(&mut self, _world: &World, _pos: BlockPos) {}

    /// 本维度的设备权限。未装配容器锁的宿主保持原行为。
    fn ports(&self) -> Option<&mw_logistics::logistics_x_later::Ports> {
        None
    }
    /// 这一格是不是可接管的箱子方块。
    fn is_chest_block(&self, world: &World, pos: BlockPos) -> bool;
    /// 这一格是不是只给控制器取放的设备（例如基础熔炉），管线不接。
    fn is_device_block(&self, _world: &World, _pos: BlockPos) -> bool {
        false
    }
    /// 取得这种设备的存储句柄。
    fn device_endpoint(&mut self, _world: &World, _pos: BlockPos) -> Option<Shared<dyn ItemStore>> {
        None
    }
    /// 取得这一格箱子的身份编号和共享存储句柄。
    fn chest_endpoint(
        &mut self,
        world: &World,
        pos: BlockPos,
    ) -> Option<(usize, Shared<dyn ItemStore>)>;
    /// 这一格的端点是否由别处的容器合成（联柜器）。合成端点在周围变化后要重新取。
    fn is_collective(&self, _world: &World, _pos: BlockPos) -> bool {
        false
    }
    /// 查询已实例化箱子的当前身份编号，用于判断拆毁后是否已换新箱。
    fn chest_identity(&self, pos: BlockPos) -> Option<usize>;
    /// 这个方块是缓冲箱时返回它的档位（0 到 3），否则 `None`。
    fn buffer_tier(&self, _block: BlockId) -> Option<u8> {
        None
    }
}
