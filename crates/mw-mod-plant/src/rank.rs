//! 厂房之间的关系：谁套着谁、同一间里谁管事。
//!
//! 打通隔墙后一间厂房里会有两个同种终端。设备和出入口只归坐标靠前的那个，另一个让位，
//! 手里的料交过去；否则同一批设备会被算两遍。

use std::collections::BTreeMap;

use mw_plant_hall::{depths, inner_minimum};
use mw_world::BlockPos;

use crate::site::PlantSite;

impl PlantSite {
    /// 重算嵌套层数与各层开工洁净度。
    pub(crate) fn rank(&mut self) {
        let formed: Vec<_> = self
            .halls
            .iter()
            .filter_map(|(&p, h)| Some((p, h.kind, &h.formed.as_ref()?.interior)))
            .collect();
        let rooms: Vec<_> = formed.iter().map(|f| f.2).collect();
        let layers = depths(&rooms);
        let halls = &self.catalog.halls;
        let own = |kind: usize| halls.get(kind).map_or(0, |h| h.min_cleanliness);
        let mut order: Vec<usize> = (0..formed.len()).collect();
        order.sort_by_key(|&i| layers[i]);
        let mut ranked = Vec::new();
        for i in order {
            let outer: Vec<u8> = ranked
                .iter()
                .filter(|&&(j, _)| mw_plant_hall::depths(&[rooms[i], rooms[j]])[0] == 2)
                .map(|&(_, need)| need)
                .collect();
            ranked.push((i, inner_minimum(own(formed[i].1), &outer)));
        }
        let result: Vec<(BlockPos, usize, u8)> = ranked
            .into_iter()
            .map(|(i, need)| (formed[i].0, layers[i], need))
            .collect();
        for (pos, depth, required) in result {
            if let Some(hall) = self.halls.get_mut(&pos) {
                hall.dirty |= hall.depth != depth;
                hall.depth = depth;
                hall.required = required;
            }
        }
        self.settle_owners();
    }

    /// 同一间里有同种终端的，靠后的让给最靠前的。
    fn settle_owners(&mut self) {
        let mut owners = BTreeMap::new();
        for (&pos, hall) in &self.halls {
            let Some(formed) = &hall.formed else {
                continue;
            };
            let mut earlier = self.halls.range(..pos).filter(|(_, h)| h.kind == hall.kind);
            let owner = earlier.find(|(&p, h)| h.formed.is_some() && formed.interior.contains(p));
            owners.insert(pos, owner.map(|(&p, _)| p));
        }
        for (pos, hall) in &mut self.halls {
            let owner = owners.get(pos).copied().flatten();
            if hall.yields_to != owner {
                hall.yields_to = owner;
                // 设备和口要重新分，从头清点一遍。
                hall.stale = true;
            }
        }
    }

    /// 让位的终端清点完后，把手里的料和路上的货交给管事的那个。
    pub(crate) fn hand_over(&mut self) {
        let given: Vec<_> = self
            .halls
            .values_mut()
            .filter(|h| h.survey.is_none() && !h.stale && h.saved_line.is_none())
            .filter_map(|h| Some((h.yields_to?, h.empty_out())))
            .collect();
        for (owner, stock) in given {
            if let Some(hall) = self.halls.get_mut(&owner) {
                hall.line.absorb(stock);
            }
        }
    }
}
