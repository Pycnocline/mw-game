//! 巨库的成形与容量：只按记下的库网摆放算，区块流出不影响。

use mw_vault::bulk::{self, LAYER_CELLS, MAX_LAYERS, RADIUS};
use mw_vault::channels::DeviceKind;
use mw_vault::media::Medium;
use mw_world::BlockPos;

use crate::racks::Racks;
use crate::role::Role;
use crate::site::Site;

/// 这个角色是不是巨库控制器，是的话装哪种介质。
fn medium_of(role: Role) -> Option<Medium> {
    match role {
        Role::Device(DeviceKind::BulkItem) => Some(Medium::Item),
        Role::Device(DeviceKind::BulkFluid) => Some(Medium::Fluid),
        _ => None,
    }
}

impl Site {
    /// `core` 处是巨库控制器时给出介质。
    pub fn bulk_medium(&self, core: BlockPos) -> Option<Medium> {
        self.role_at(core).and_then(medium_of)
    }

    /// 控制器上方从第一层起连续叠满的层数。
    ///
    /// 两座的储量层会重叠时，只有坐标靠前的那一座算数，储量块不会算两次。
    pub fn bulk_layers(&self, core: BlockPos) -> u32 {
        if self.bulk_medium(core).is_none() || self.overlaps_earlier(core) {
            return 0;
        }
        let full = |dy: i32| {
            (-RADIUS..=RADIUS).all(|dx| {
                (-RADIUS..=RADIUS)
                    .all(|dz| self.role_at(core.offset([dx, dy, dz])) == Some(Role::BulkCell))
            })
        };
        (1..=MAX_LAYERS as i32).take_while(|&dy| full(dy)).count() as u32
    }

    fn overlaps_earlier(&self, core: BlockPos) -> bool {
        let (reach, height) = (RADIUS * 2, MAX_LAYERS as i32);
        self.placed()
            .take_while(|&(p, _)| p < core)
            .any(|(p, role)| {
                medium_of(role).is_some()
                    && (p.x - core.x).abs() <= reach
                    && (p.z - core.z).abs() <= reach
                    && (p.y - core.y).abs() < height
            })
    }

    /// 一座巨库成形用掉的储量块数。
    pub fn bulk_cells(&self, core: BlockPos) -> u32 {
        self.bulk_layers(core) * LAYER_CELLS
    }
}

impl Racks {
    /// `pos` 处记着的是巨库存储。
    pub fn is_bulk(&self, pos: BlockPos) -> bool {
        self.disk(pos, 0).is_some_and(bulk::is_bulk)
    }

    /// 按当前摆放对齐各巨库的容量：新控制器建空库，层数变了改上限，拆掉的空库删掉。
    ///
    /// 层数变少时库里的东西不丢，只是存不进去。
    pub fn sync_bulk(&mut self, site: &Site) {
        let cores: Vec<(BlockPos, Medium)> = site
            .placed()
            .filter_map(|(p, role)| Some((p, medium_of(role)?)))
            .collect();
        for &(pos, medium) in &cores {
            let limits = bulk::limits(site.bulk_layers(pos));
            if self
                .disk(pos, 0)
                .is_some_and(|d| d.limits == limits && d.medium == medium)
            {
                continue;
            }
            let mut store = self.eject(pos, 0).unwrap_or_else(|| bulk::store(medium));
            // 原位换了另一种控制器：空库换成新介质，有东西的保留原样。
            if store.medium != medium && store.used() == 0 {
                store = bulk::store(medium);
            }
            store.limits = limits;
            // 刚取出的位置一定空着。
            let _ = self.insert(pos, 0, store);
        }
        let gone: Vec<BlockPos> = self
            .positions()
            .into_iter()
            .filter(|&p| {
                site.bulk_medium(p).is_none()
                    && self.is_bulk(p)
                    && self.disk(p, 0).is_some_and(|d| d.used() == 0)
            })
            .collect();
        for pos in gone {
            self.eject(pos, 0);
            self.racks.remove(&pos);
        }
    }
}
