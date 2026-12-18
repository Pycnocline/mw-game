//! 开局时把存档里的库网、管线标签和箱子读回来。读不出的域只报告，不影响开局。

use crate::conduits::Conduits;
use crate::containers::Containers;
use crate::industry::Industry;
use crate::saving::Saving;
use crate::vault::VaultNet;
use mw_world::BlockRegistry;

pub(crate) fn load(
    registry: &dyn BlockRegistry,
    industry: &Industry,
    saving: Option<&Saving>,
) -> (VaultNet, Conduits, Containers) {
    let mut vault = VaultNet::new(registry);
    let mut conduits = Conduits::new(registry);
    if let Some(s) = saving {
        for problem in s.with_store(|store| vault.load_state(store, industry.items())) {
            eprintln!("存档里的库网状态读不出：{problem}");
        }
        for problem in s.with_store(|store| conduits.load_state(store)) {
            eprintln!("存档里的管线标签读不出：{problem}");
        }
    }
    let containers = crate::containers_save::open(registry, industry.items(), saving);
    (vault, conduits, containers)
}
