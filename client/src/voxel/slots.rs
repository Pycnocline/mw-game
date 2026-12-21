//! Map from the world's stable logical texture ids to the renderer's resident
//! slots. Logical ids can be sparse and large; slots are dense and 16-bit, with
//! slot 0 kept for the missing-texture tile. The renderer owns this mapping, so
//! the world only ever carries stable ids.
use std::collections::HashMap;

#[derive(Clone, Debug, Default)]
pub struct TextureSlots {
    map: HashMap<u32, u16>,
}

impl TextureSlots {
    /// One slot per distinct logical id used by `blocks`, in id order, so the
    /// same block table always yields the same slots.
    pub fn from_blocks(blocks: &[(String, [u32; 6])]) -> Result<Self, String> {
        Self::from_blocks_and(blocks, [])
    }

    /// Like [`Self::from_blocks`], plus ids that no block lists, such as the
    /// textures of multi-box models.
    pub fn from_blocks_and(
        blocks: &[(String, [u32; 6])],
        extra: impl IntoIterator<Item = u32>,
    ) -> Result<Self, String> {
        let mut ids: Vec<u32> = blocks.iter().flat_map(|b| b.1).chain(extra).collect();
        ids.sort_unstable();
        ids.dedup();
        // 超出一页的编号不占槽位，显示缺失贴图，不让玩家进不了世界。
        let room = usize::from(u16::MAX) - 1;
        if ids.len() > room {
            eprintln!(
                "{} 种贴图超出一页的槽位上限，{} 种显示缺失贴图",
                ids.len(),
                ids.len() - room
            );
            ids.truncate(room);
        }
        let map = ids
            .iter()
            .zip(1u16..)
            .map(|(&id, slot)| (id, slot))
            .collect();
        Ok(Self { map })
    }

    /// Resident slot of a logical id; unknown ids show the missing tile.
    pub fn slot(&self, id: u32) -> u16 {
        self.map.get(&id).copied().unwrap_or(0)
    }

    /// Number of resident slots including the reserved missing tile.
    pub fn len(&self) -> usize {
        self.map.len() + 1
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// The block table rewritten in slot numbers, for the tile builder.
    pub fn blocks(&self, blocks: &[(String, [u32; 6])]) -> Vec<(String, [u16; 6])> {
        blocks
            .iter()
            .map(|(n, t)| (n.clone(), t.map(|id| self.slot(id))))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blocks() -> Vec<(String, [u32; 6])> {
        vec![
            ("a".into(), [900_000, 900_000, 7, 7, 900_000, 900_000]),
            ("b".into(), [70_000, 70_000, 70_000, 70_000, 70_000, 7]),
        ]
    }

    #[test]
    fn sparse_ids_become_dense_slots_in_id_order() {
        let s = TextureSlots::from_blocks(&blocks()).unwrap();
        assert_eq!((s.slot(7), s.slot(70_000), s.slot(900_000)), (1, 2, 3));
        assert_eq!(s.len(), 4);
    }

    #[test]
    fn extra_ids_get_slots_too() {
        let s = TextureSlots::from_blocks_and(&blocks(), [5, 70_000]).unwrap();
        assert_eq!((s.slot(5), s.slot(7), s.slot(70_000)), (1, 2, 3));
    }

    #[test]
    fn unknown_id_is_the_missing_tile() {
        assert_eq!(TextureSlots::from_blocks(&blocks()).unwrap().slot(5), 0);
    }

    #[test]
    fn rewritten_table_uses_slots_only() {
        let s = TextureSlots::from_blocks(&blocks()).unwrap();
        assert_eq!(s.blocks(&blocks())[0].1, [3, 3, 1, 1, 3, 3]);
    }

    #[test]
    fn order_of_blocks_does_not_change_slots() {
        let mut rev = blocks();
        rev.reverse();
        let (a, b) = (
            TextureSlots::from_blocks(&blocks()).unwrap(),
            TextureSlots::from_blocks(&rev).unwrap(),
        );
        assert!([7, 70_000, 900_000].iter().all(|&i| a.slot(i) == b.slot(i)));
    }
}
