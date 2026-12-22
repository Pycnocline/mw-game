//! 机器进出面的画面数据：单机直接读本机工厂线，联机随 `MWG1` 回复带给客户端。

use crate::industry::Industry;
use mw_world::BlockPos;

/// 一台改过进出面的机器。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FaceMark {
    /// 机器所在格。
    pub cell: [i32; 3],
    /// 六个面的打包值，编码见 `mw_machine::Machine::faces`。
    pub faces: u16,
}

impl Industry {
    /// `center` 附近改过进出面的机器，范围同 `Workshop::faces_near`。
    pub fn face_marks(&self, center: [i32; 3], radius: i32) -> Vec<FaceMark> {
        let at = BlockPos::new(center[0], center[1], center[2]);
        self.shop
            .faces_near(at, radius)
            .into_iter()
            .map(|(p, faces)| FaceMark {
                cell: [p.x, p.y, p.z],
                faces,
            })
            .collect()
    }
}
