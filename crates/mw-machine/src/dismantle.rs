//! 机器被拆掉时手里的东西怎么归还。

use crate::machine::Machine;
use crate::recipe::ItemId;

impl Machine {
    /// Everything the machine holds, for when it is broken: stock, output and the
    /// inputs of unfinished batches. No item is lost.
    pub fn dismantle(self) -> Vec<(ItemId, u32)> {
        let mut all: std::collections::BTreeMap<ItemId, u32> = Default::default();
        let held = self.input.items().into_iter().chain(self.output.items());
        let unfinished = self.batches.iter().flat_map(|b| b.inputs.iter().copied());
        for (item, n) in held.chain(unfinished) {
            *all.entry(item).or_default() += n;
        }
        all.into_iter().filter(|&(_, n)| n > 0).collect()
    }
}
