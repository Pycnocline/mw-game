//! 罗盘与档案柜命令。

use crate::{ruins, ArchiveMarked, Generation, EXTENDED};
use mw_ruins::world_deep_ruins_later::{compass_bearing, COMPASS_RANGE};
use mw_ruins::ArchiveKind;
use std::collections::btree_map::Entry;

impl Generation {
    pub(crate) fn version_in_use(&self) -> Result<u32, String> {
        self.world
            .version
            .or(self.source.as_ref().map(|_| EXTENDED))
            .ok_or_else(|| "请先选择存档生成器".into())
    }
    pub(crate) fn compass(&self, x: &str, z: &str) -> Result<Vec<u8>, String> {
        let number = |n: &str| n.parse::<i32>().map(i64::from).map_err(|_| "坐标格式无效");
        let from = [number(x)?, number(z)?];
        let version = self.version_in_use()?;
        let found = self.gen.ruin_remnants(version, from, COMPASS_RANGE);
        Ok(compass_bearing(from, &found).map_or_else(Vec::new, |b| vec![b.0]))
    }
    pub(crate) fn archive(&mut self, player: u64, at: [&str; 3]) -> Result<Vec<u8>, String> {
        let number = |n: &str| n.parse::<i32>().map_err(|_| "坐标格式无效");
        let pos = [number(at[0])?, number(at[1])?, number(at[2])?];
        let version = self.version_in_use()?;
        let chunk = mw_world::BlockPos::new(pos[0], pos[1], pos[2]).chunk();
        let existing = match &self.source {
            Some(read) => read("home", chunk)?,
            None => None,
        };
        let (ruin, kind) = self.gen.archive_at(version, pos.map(i64::from), existing)?;
        let marks = match self.marks.entry((ruin, kind as u8)) {
            Entry::Occupied(e) => e.get().clone(),
            Entry::Vacant(e) => e.insert(self.gen.archive_marks(kind, ruin)?).clone(),
        };
        self.world.version = Some(version);
        let out = ruins::encode_marks(&marks);
        let layer = match kind {
            ArchiveKind::Near => 1,
            ArchiveKind::Far => 3,
            ArchiveKind::Deep => 4,
        };
        self.opened.push(ArchiveMarked {
            player,
            layer,
            ruin,
            marks,
        });
        Ok(out)
    }
}
