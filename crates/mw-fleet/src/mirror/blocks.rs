//! 照服务端给的方块摆好空间，登记会转的部件。
use super::Spin;
use crate::catalog::Catalog;
use crate::fleet::{Berth, Fleet, State};
use crate::ground::{cell, pos};
use crate::launch::bounds;
use crate::seen::{VehicleBlocks, VehicleView};
use mw_space_store::{SpaceKey, Spaces};
use mw_vehicle::{Controls, Part};
use mw_world::{BlockId, BlockPos, AIR};
use std::collections::BTreeMap;

/// 空间里的方块改成服务端给的那样，没变的格子不动，画面只重建变了的地方。
pub(super) fn fill(
    spaces: &mut Spaces,
    key: SpaceKey,
    blocks: &VehicleBlocks,
    lookup: &dyn Fn(&str) -> Option<BlockId>,
) {
    let ids: Vec<BlockId> = blocks
        .names
        .iter()
        .map(|n| lookup(n).unwrap_or(AIR))
        .collect();
    let want: BTreeMap<BlockPos, BlockId> = blocks
        .cells
        .iter()
        .filter_map(|(p, i)| Some((pos(*p), *ids.get(usize::from(*i))?)))
        .collect();
    if spaces.get(key).is_none() {
        let cells: Vec<_> = want.into_iter().collect();
        spaces.restore(key, &cells, Vec::new());
        return;
    }
    let Some(space) = spaces.get_mut(key) else {
        return;
    };
    for (p, _) in space.cells() {
        if !want.contains_key(&p) {
            space.set(p, AIR);
        }
    }
    for (p, id) in want {
        if space.get(p) != id {
            space.set(p, id);
        }
    }
}

/// 按新的方块登记一辆，已有的保留轮子转到哪了。
pub(super) fn moor(fleet: &mut Fleet, spaces: &Spaces, catalog: &Catalog, v: &VehicleView) {
    let key = SpaceKey(v.key);
    let Some(space) = spaces.get(key) else {
        return;
    };
    let parts = space
        .cells()
        .into_iter()
        .filter_map(|(p, id)| {
            let part = catalog.cell(id)?.part;
            matches!(part, Part::Wheel | Part::Propeller(_))
                .then(|| (v.heading.turn(cell(p)), part))
        })
        .collect();
    let old = fleet.berths.remove(&key);
    let (pose, roll, steer) = match old.map(|b| b.state) {
        Some(State::Mirrored(pose, spin)) => (pose, spin.roll, spin.steer),
        _ => (v.pose, 0.0, 0.0),
    };
    let spin = Spin {
        parts,
        controls: Controls::default(),
        roll,
        steer,
    };
    let berth = Berth {
        state: State::Mirrored(pose, spin),
        heading: v.heading,
        core: v.core.map(pos),
        loose: false,
        bounds: bounds(space),
        before: pose,
    };
    fleet.berths.insert(key, berth);
}
