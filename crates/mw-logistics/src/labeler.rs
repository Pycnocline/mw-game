//! The hand labeler: what each click, drag and sweep does to the tag map.
//! Only conduit blocks can be tagged. No cargo is ever touched here.

use crate::conduit::{ConduitBlocks, Family};
use crate::tag::{Tag, TagMap};
use mw_world::{BlockAccess, BlockPos, Face};
use std::collections::{BTreeSet, VecDeque};

pub struct Labeler<'a, W: BlockAccess> {
    pub world: &'a W,
    pub blocks: &'a ConduitBlocks,
}

impl<W: BlockAccess> Labeler<'_, W> {
    fn family(&self, p: BlockPos) -> Option<Family> {
        self.blocks.get(self.world.block(p)?).map(|(f, _)| f)
    }

    /// Right click: the tag of the conduit under the cursor.
    pub fn pick(&self, tags: &TagMap, p: BlockPos) -> Option<Tag> {
        self.family(p).map(|_| tags.tag_at(p))
    }

    /// Left click. Returns how many cells changed (0 or 1).
    pub fn tag_cell(&self, tags: &mut TagMap, p: BlockPos, tag: Tag) -> usize {
        usize::from(self.family(p).is_some() && tags.set(p, tag))
    }

    /// Drag: tags every conduit of the first cell's family along `path`.
    /// Cells of another family or without a conduit are left alone.
    pub fn tag_line(&self, tags: &mut TagMap, path: &[BlockPos], tag: Tag) -> usize {
        let Some(family) = path.iter().find_map(|&p| self.family(p)) else {
            return 0;
        };
        path.iter()
            .filter(|&&p| self.family(p) == Some(family) && tags.set(p, tag))
            .count()
    }

    /// Sweep: retags the whole connected group of conduits that share the
    /// start cell's family and tag. Other tags and families stop the sweep.
    pub fn tag_network(&self, tags: &mut TagMap, start: BlockPos, tag: Tag) -> usize {
        let Some(family) = self.family(start) else {
            return 0;
        };
        let old = tags.tag_at(start);
        let (mut seen, mut queue) = (BTreeSet::from([start]), VecDeque::from([start]));
        while let Some(p) = queue.pop_front() {
            for f in Face::ALL {
                let n = p.neighbor(f);
                if self.family(n) == Some(family) && tags.tag_at(n) == old && seen.insert(n) {
                    queue.push_back(n);
                }
            }
        }
        seen.into_iter().filter(|&p| tags.set(p, tag)).count()
    }
}
