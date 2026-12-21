//! 输电线路相关的存档域：远程站配对与线路开关状态。

use crate::workshop::Workshop;
use mw_machine::{RemoteLinksSave, SwitchStatesSave};
use mw_runtime::{load_all, save_all, StateStore, StoreError};

impl Workshop {
    pub(crate) fn save_wires(&mut self, store: &mut dyn StateStore) -> Vec<(String, StoreError)> {
        let links = RemoteLinksSave {
            factory: &mut self.factory,
        };
        let mut failed = save_all(store, &[&links]);
        let switches = SwitchStatesSave::new(&mut self.factory);
        failed.extend(save_all(store, &[&switches]));
        failed
    }

    pub(crate) fn load_wires(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let mut links = RemoteLinksSave {
            factory: &mut self.factory,
        };
        let mut problems = load_all(store, &mut [&mut links]);
        let mut switches = SwitchStatesSave::new(&mut self.factory);
        problems.extend(load_all(store, &mut [&mut switches]));
        problems
    }
}
