//! 放工艺卡的方块：自动装配台放装配卡，供料口放加工卡，每个 [`CARD_SLOTS`] 张。
//!
//! 卡按编码后的字节保存（见 `mw_vault::codec`），这里不解读内容。编号在方块存在期间不变，
//! 制作任务用它记住把料送给哪一台。

use std::collections::{BTreeMap, BTreeSet};

use mw_world::BlockPos;

use crate::Site;

/// 一个方块能放的工艺卡张数。
pub const CARD_SLOTS: usize = 8;

const VERSION: u8 = 1;

/// 一台装着工艺卡的方块。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Provider {
    pub id: u32,
    pub cards: [Option<Vec<u8>>; CARD_SLOTS],
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Providers {
    by_pos: BTreeMap<BlockPos, Provider>,
    issued: u32,
}

impl Providers {
    pub fn get(&self, pos: BlockPos) -> Option<&Provider> {
        self.by_pos.get(&pos)
    }

    /// 全部装过卡的方块，按位置升序。
    pub fn iter(&self) -> impl Iterator<Item = (BlockPos, &Provider)> {
        self.by_pos.iter().map(|(&p, v)| (p, v))
    }

    /// 编号对应的位置。
    pub fn position(&self, id: u32) -> Option<BlockPos> {
        self.by_pos
            .iter()
            .find(|(_, p)| p.id == id)
            .map(|(&pos, _)| pos)
    }

    /// 放进空位。位置被占或超范围时原样退回。
    pub fn insert(&mut self, pos: BlockPos, slot: usize, card: Vec<u8>) -> Result<(), Vec<u8>> {
        if slot >= CARD_SLOTS {
            return Err(card);
        }
        let issued = &mut self.issued;
        let p = self.by_pos.entry(pos).or_insert_with(|| {
            *issued += 1;
            Provider {
                id: *issued,
                ..Provider::default()
            }
        });
        if p.cards[slot].is_some() {
            return Err(card);
        }
        p.cards[slot] = Some(card);
        Ok(())
    }

    pub fn take(&mut self, pos: BlockPos, slot: usize) -> Option<Vec<u8>> {
        self.by_pos.get_mut(&pos)?.cards.get_mut(slot)?.take()
    }

    /// 方块被拆时取走全部卡，编号作废。
    pub fn remove(&mut self, pos: BlockPos) -> Vec<Vec<u8>> {
        let removed = self.by_pos.remove(&pos);
        removed.map_or_else(Vec::new, |p| p.cards.into_iter().flatten().collect())
    }

    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        out.extend(self.issued.to_le_bytes());
        out.extend((self.by_pos.len() as u32).to_le_bytes());
        for (pos, p) in &self.by_pos {
            for v in [pos.x, pos.y, pos.z] {
                out.extend(v.to_le_bytes());
            }
            out.extend(p.id.to_le_bytes());
            for card in &p.cards {
                let bytes = card.as_deref().unwrap_or_default();
                out.extend((bytes.len() as u32).to_le_bytes());
                out.extend(bytes);
            }
        }
        out
    }

    pub fn load(bytes: &[u8]) -> Result<Self, String> {
        let mut rest = bytes;
        let mut take = |n: usize| -> Result<&[u8], String> {
            if rest.len() < n {
                return Err("工艺卡存档被截断".into());
            }
            let (head, tail) = rest.split_at(n);
            rest = tail;
            Ok(head)
        };
        let word = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        if take(1)?[0] != VERSION {
            return Err("工艺卡存档版本不认识".into());
        }
        let mut out = Self {
            issued: word(take(4)?),
            ..Self::default()
        };
        for _ in 0..word(take(4)?) {
            let x = word(take(4)?) as i32;
            let y = word(take(4)?) as i32;
            let z = word(take(4)?) as i32;
            let mut p = Provider {
                id: word(take(4)?),
                ..Provider::default()
            };
            for card in &mut p.cards {
                let n = word(take(4)?) as usize;
                let bytes = take(n)?;
                *card = (!bytes.is_empty()).then(|| bytes.to_vec());
            }
            out.by_pos.insert(BlockPos::new(x, y, z), p);
        }
        if !rest.is_empty() {
            return Err("工艺卡存档末尾有多余数据".into());
        }
        Ok(out)
    }
}

impl Site {
    /// 和 `term` 挨着同一张网络的在线设备，按位置升序（不含 `term` 自己）。
    pub fn peers_of(&self, term: BlockPos) -> Vec<BlockPos> {
        let labels = &self.topology().labels;
        let touching = |p: BlockPos| -> BTreeSet<usize> {
            let around = [
                [1, 0, 0],
                [-1, 0, 0],
                [0, 1, 0],
                [0, -1, 0],
                [0, 0, 1],
                [0, 0, -1],
            ];
            around
                .iter()
                .filter_map(|&d| {
                    let n = p.offset(d);
                    labels.get(&[n.x, n.y, n.z]).copied()
                })
                .collect()
        };
        if !self.online(term) {
            return Vec::new();
        }
        let mine = touching(term);
        self.placed()
            .map(|(pos, _)| pos)
            .filter(|&pos| pos != term && self.online(pos) && !touching(pos).is_disjoint(&mine))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_keep_their_slot_and_the_block_keeps_its_number_across_a_save() {
        let mut p = Providers::default();
        let at = BlockPos::new(-3, 7, 9);
        assert!(p.insert(at, 2, vec![1, 2, 3]).is_ok());
        assert_eq!(p.insert(at, 2, vec![4]), Err(vec![4]));
        assert!(p.insert(at, CARD_SLOTS, vec![4]).is_err());
        let back = Providers::load(&p.save()).unwrap();
        assert_eq!(back, p);
        assert_eq!(back.position(back.get(at).unwrap().id), Some(at));
        assert!(Providers::load(&p.save()[..10]).is_err());
        assert_eq!(p.remove(at), vec![vec![1, 2, 3]]);
    }
}
