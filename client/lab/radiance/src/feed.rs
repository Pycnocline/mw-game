//! 装配入口往网格里送区块的队列。渲染器拿走通道后，这一端仍留在装配入口手里。
use mw_graphics::grid::{Material, VoxelGrid, CELLS};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use wgpu::Queue;

enum Change {
    Materials(Vec<Material>),
    Set([i32; 3], Box<[u32; CELLS]>),
    Remove([i32; 3]),
}

/// 待写入网格的区块变化。克隆出来的是同一个队列。
#[derive(Clone, Default)]
pub struct Feed(Rc<RefCell<VecDeque<Change>>>);

impl Feed {
    /// 材质表，第 `i` 项对应格里的编号 `i`。要先于用到它的区块送进来。
    pub fn set_materials(&self, materials: Vec<Material>) {
        self.0.borrow_mut().push_back(Change::Materials(materials));
    }

    /// 区块加载或改动。格编码见 [`mw_graphics::grid::cell`]。
    pub fn set(&self, chunk: [i32; 3], cells: Box<[u32; CELLS]>) {
        self.0.borrow_mut().push_back(Change::Set(chunk, cells));
    }

    /// 区块卸载。
    pub fn remove(&self, chunk: [i32; 3]) {
        self.0.borrow_mut().push_back(Change::Remove(chunk));
    }

    pub(crate) fn drain(&self, queue: &Queue, grid: &mut VoxelGrid) {
        for change in self.0.borrow_mut().drain(..) {
            match change {
                Change::Materials(m) => grid.set_materials(queue, &m),
                Change::Set(chunk, cells) => grid.set(queue, chunk, &cells),
                Change::Remove(chunk) => grid.remove(queue, chunk),
            }
        }
    }
}
