//! 标过签的管线：哪些格子要挂标签牌、挂在哪几面、什么图标和颜色。画成什么样由桌面客户端决定。

use crate::game::VoxelGame;
use mw_world::{connection_mask, BlockPos, BlockRegistry, Face};

/// 只挂这么远（格）以内的牌子。
const RADIUS: i32 = 16;
/// 一帧最多挂牌的格数。
const MAX_PLATES: usize = 96;
/// 没选外观的标签按号轮用这么多种颜色和图标，和材质包的预设一致。
const COLORS: u16 = 16;
const ICONS: u16 = 32;

/// 一格管线上的标签牌。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagPlate {
    /// 管线所在格。
    pub cell: [i32; 3],
    /// 方块名，决定管身粗细。
    pub block: String,
    /// 没接臂的面，用朝外的单位步长表示。
    pub open: Vec<[i32; 3]>,
    /// 图标序号。
    pub icon: u16,
    /// 颜色序号。
    pub color: u8,
}

impl VoxelGame {
    /// 玩家附近要挂的标签牌。单机读本机工厂线，联机用服务端下发的。
    pub fn tag_plates(&self) -> Vec<TagPlate> {
        let at = self.player().body.pos.floor().as_ivec3().to_array();
        let near = |c: &[i32; 3]| (0..3).all(|i| (c[i] - at[i]).abs() <= RADIUS);
        let cells: Vec<([i32; 3], u16)> = match &self.remote_life {
            Some(life) => life.marks.labels.cells.clone(),
            None => self.conduits().map_or_else(Vec::new, |c| {
                let entries = c.tags().entries();
                entries.map(|(p, t)| ([p.x, p.y, p.z], t)).collect()
            }),
        };
        let cells = cells.into_iter().filter(|(c, t)| *t != 0 && near(c));
        cells
            .take(MAX_PLATES)
            .filter_map(|(c, t)| self.tag_plate(c, t))
            .collect()
    }

    fn tag_plate(&self, cell: [i32; 3], tag: u16) -> Option<TagPlate> {
        let pos = BlockPos::new(cell[0], cell[1], cell[2]);
        let block = self.registry.def(self.block(pos)?)?.name.clone();
        let joined = connection_mask(self.dim.streamer.world(), &*self.registry, pos);
        let open = Face::ALL.iter().enumerate();
        let open = open.filter(|(i, _)| joined & (1 << i) == 0).map(|(_, f)| {
            let n = pos.neighbor(*f);
            [n.x - pos.x, n.y - pos.y, n.z - pos.z]
        });
        let look = self.tag_look(tag);
        let turn = (tag - 1) / COLORS % ICONS;
        Some(TagPlate {
            cell,
            block,
            open: open.collect(),
            icon: look.icon.unwrap_or(turn),
            color: look.color.unwrap_or(((tag - 1) % COLORS) as u8),
        })
    }
}
