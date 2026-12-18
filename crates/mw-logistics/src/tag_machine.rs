//! The labeler machine: tags the untagged conduit networks next to it.
//! It never overwrites a tag and spends energy only when it changes something.

use crate::conduit::ConduitBlocks;
use crate::labeler::Labeler;
use crate::pump::Power;
use crate::tag::{Tag, TagMap};
use crate::Blocked;
use mw_world::{BlockAccess, BlockPos, Face};

/// Energy units for one working cycle that changed at least one cell.
pub const LABEL_COST: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TagMachine {
    pub at: BlockPos,
    /// The tag it applies. 0 would only clear, so it is refused.
    pub tag: Tag,
}

impl TagMachine {
    /// One cycle. Returns how many cells were tagged. Adjacent networks that
    /// already carry a tag are left alone; if nothing else could be done the
    /// reason is [`Blocked::AlreadyTagged`], and with nothing adjacent at all
    /// it is [`Blocked::NoRoute`]. No energy is drawn unless cells change.
    pub fn work<W: BlockAccess>(
        &self,
        world: &W,
        blocks: &ConduitBlocks,
        tags: &mut TagMap,
        power: &mut dyn Power,
    ) -> Result<usize, Blocked> {
        let lab = Labeler { world, blocks };
        let (mut targets, mut tagged) = (Vec::new(), false);
        for f in Face::ALL {
            let n = self.at.neighbor(f);
            if lab.pick(tags, n).is_none() {
                continue;
            }
            if tags.tag_at(n) == 0 {
                targets.push(n);
            } else {
                tagged = true;
            }
        }
        if self.tag == 0 || targets.is_empty() {
            return Err(if tagged {
                Blocked::AlreadyTagged
            } else {
                Blocked::NoRoute
            });
        }
        if !power.draw(LABEL_COST) {
            return Err(Blocked::NoPower);
        }
        // Two faces can touch one network: the sweep tags it once, and the
        // second start cell is then already tagged and skipped.
        let mut done = 0;
        for n in targets.into_iter() {
            if tags.tag_at(n) == 0 {
                done += lab.tag_network(tags, n, self.tag);
            }
        }
        Ok(done)
    }
}
