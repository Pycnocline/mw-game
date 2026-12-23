//! 坐在船、矿车或坐骑上的人走一步，载具跟着走一步。
use super::motion::{path_clear_with_height, TerrainView};
use super::AuthorityState;
use crate::authority::exec_vehicle;
use crate::authority::wildlife::Footing;
use crate::authority::{TerrainSnapshot, TERRAIN_ID};
use mw_session::PlayerId;
use mw_transport::{BOAT_SEAT_UP, CART_SEAT_UP, MOUNT_SEAT_UP};
use mw_world::BlockPos;

impl AuthorityState {
    /// 乘载具的人走了一步，载具跟着走。
    pub(super) fn drag_vehicle(&mut self, id: PlayerId, feet: [f32; 3]) {
        if !self.wildlife.rides(id.0) {
            return;
        }
        let Some((_, terrain)) = self.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID) else {
            return;
        };
        let view = TerrainView(&terrain.chunks);
        // 位置要写回 `wildlife`，先把三种载具各自的落脚处看好。
        let look = |seat: f32| {
            let at = [feet[0], feet[1] - seat, feet[2]];
            let low = [at[0], at[1] + 0.05, at[2]];
            let mut blocks = |p: BlockPos| {
                terrain.chunks.get(&p.chunk())?;
                Some(self.block_table.walk_boxes(&view, p))
            };
            Footing {
                water: exec_vehicle::afloat(self, at),
                rail: exec_vehicle::on_rail(self, at),
                free: path_clear_with_height(&mut blocks, low, low, 0.9),
            }
        };
        let footing = [BOAT_SEAT_UP, CART_SEAT_UP, MOUNT_SEAT_UP].map(|seat| (seat, look(seat)));
        self.wildlife.follow_rider(id.0, feet, |seat| {
            let same = footing.iter().find(|(s, _)| *s == seat);
            same.map_or_else(Footing::default, |(_, f)| *f)
        });
    }
}
