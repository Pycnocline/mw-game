//! 人站在载具上挖一格、放一格：方块已经改了，让物理跟上。
use crate::catalog::Catalog;
use crate::fleet::{Fleet, State};
use crate::ground::cell;
use crate::launch::bounds;
use crate::run::Outcome;
use mw_space_store::{SpaceKey, Spaces};
use mw_vehicle::Event;
use mw_world::BlockPos;

impl Fleet {
    /// 空间里的 `at` 已经由宿主改过，重算重量和外形；挖断时分成两辆。
    ///
    /// 返回 `None` 表示改完太大，或载具正冻结着，宿主要把那一格改回去。
    pub fn edited(
        &mut self,
        spaces: &mut Spaces,
        catalog: &Catalog,
        key: SpaceKey,
        at: BlockPos,
    ) -> Option<Outcome> {
        let b = self.berths.get(&key)?;
        let State::Live(id) = b.state else {
            return None;
        };
        let block = spaces.get(key)?.get(at);
        let events: Vec<Event> = self
            .physics
            .edit(id, b.heading.turn(cell(at)), catalog.cell(block))
            .ok()?;
        let mut out = Outcome::default();
        self.apply(spaces, catalog, &events, &mut out);
        if let (Some(b), Some(space)) = (self.berths.get_mut(&key), spaces.get(key)) {
            b.core = b.core.filter(|c| catalog.is_core(space.get(*c)));
            b.bounds = bounds(space);
        }
        Some(out)
    }
}
