//! 输电线路相关的存档域：远程站配对、线路开关状态和载具电动机的用电。

use crate::workshop::Workshop;
use mw_machine::{LineStatesSave, MotorsSave, RemoteLinksSave};
use mw_runtime::{load_all, save_all, StateStore, StoreError};

impl Workshop {
    pub(crate) fn save_wires(&mut self, store: &mut dyn StateStore) -> Vec<(String, StoreError)> {
        let links = RemoteLinksSave {
            factory: &mut self.factory,
        };
        let mut failed = save_all(store, &[&links]);
        let switches = LineStatesSave::new(&mut self.factory);
        failed.extend(save_all(store, &[&switches]));
        let motors = MotorsSave {
            factory: &mut self.factory,
        };
        failed.extend(save_all(store, &[&motors]));
        failed
    }

    pub(crate) fn load_wires(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let mut links = RemoteLinksSave {
            factory: &mut self.factory,
        };
        let mut problems = load_all(store, &mut [&mut links]);
        let mut switches = LineStatesSave::new(&mut self.factory);
        problems.extend(load_all(store, &mut [&mut switches]));
        let mut motors = MotorsSave {
            factory: &mut self.factory,
        };
        problems.extend(load_all(store, &mut [&mut motors]));
        problems
    }
}
