//! 扳手断面：线缆某一面不接。这张表由库网保管和存档，再写给世界用于画连接臂。

use mw_world::{BlockPos, Face, World};

use crate::role::Role;
use crate::site::Site;

/// 存档里一条记录的字节数：坐标三个 i32 加一个掩码。
const RECORD: usize = 13;

impl Site {
    /// 断开或接回 `pos` 朝 `face` 的连接。任一侧已断开就两侧一起接回。
    /// 只有线缆能断面。返回操作后是否处于断开状态。
    pub fn toggle_cut(&mut self, pos: BlockPos, face: Face) -> Option<bool> {
        if !matches!(self.role_at(pos), Some(Role::Line(..))) {
            return None;
        }
        let other = pos.neighbor(face);
        let (here, there) = (bit(face), bit(face.opposite()));
        let cut = self.cut_mask(pos) & here != 0 || self.cut_mask(other) & there != 0;
        if cut {
            self.put_cut(pos, self.cut_mask(pos) & !here);
            self.put_cut(other, self.cut_mask(other) & !there);
        } else {
            self.put_cut(pos, self.cut_mask(pos) | here);
        }
        self.touch();
        Some(!cut)
    }

    /// `pos` 自身断开的面，第 i 位对应 `Face::ALL[i]`。
    pub fn cut_mask(&self, pos: BlockPos) -> u8 {
        self.cuts.get(&pos).copied().unwrap_or(0)
    }

    /// `center` 各轴 `radius` 格以内有断面的线缆和它们的掩码。
    pub fn cuts_near(&self, center: BlockPos, radius: i32) -> Vec<(BlockPos, u8)> {
        let near = |p: &BlockPos| {
            let d = [p.x - center.x, p.y - center.y, p.z - center.z];
            d.iter().all(|v| v.abs() <= radius)
        };
        let cuts = self.cuts.iter().filter(|(p, _)| near(p));
        cuts.map(|(&p, &m)| (p, m)).collect()
    }

    fn put_cut(&mut self, pos: BlockPos, mask: u8) {
        if self.cut_mask(pos) == mask {
            return;
        }
        if mask == 0 {
            self.cuts.remove(&pos);
        } else {
            self.cuts.insert(pos, mask);
        }
        self.cut_changes.push(pos);
    }

    pub(crate) fn drop_cuts(&mut self, pos: BlockPos) {
        self.put_cut(pos, 0);
    }

    /// 把上次以来的断面变化写给世界。
    pub fn sync_cuts(&mut self, world: &mut World) {
        for pos in std::mem::take(&mut self.cut_changes) {
            world.set_cut(pos, self.cut_mask(pos));
        }
    }

    pub fn save_cuts(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.cuts.len() * RECORD);
        for (p, &mask) in &self.cuts {
            for v in [p.x, p.y, p.z] {
                out.extend_from_slice(&v.to_le_bytes());
            }
            out.push(mask);
        }
        out
    }

    /// 读回断面表，替换现有内容。长度不对时不改动。
    pub fn load_cuts(&mut self, bytes: &[u8]) -> Result<(), String> {
        if bytes.len() % RECORD != 0 {
            return Err("断面数据长度不对".into());
        }
        for pos in self.cuts.keys().copied().collect::<Vec<_>>() {
            self.put_cut(pos, 0);
        }
        for r in bytes.chunks_exact(RECORD) {
            let at = |i: usize| i32::from_le_bytes([r[i], r[i + 1], r[i + 2], r[i + 3]]);
            self.put_cut(BlockPos::new(at(0), at(4), at(8)), r[12]);
        }
        self.touch();
        Ok(())
    }
}

fn bit(face: Face) -> u8 {
    let i = Face::ALL.iter().position(|&f| f == face).unwrap_or(0);
    1 << i
}
