//! 机器六个面的进出设置。只管按面接上来的物品管；不设就是都通。

use crate::machine::Machine;
use mw_world::BlockPos;

/// 六个面的朝向，下标就是面号：东、西、上、下、南、北。
pub const FACE_STEPS: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// `peer` 挨在 `pos` 的哪个面上；不相邻返回 `None`。
pub fn face_toward(pos: BlockPos, peer: BlockPos) -> Option<usize> {
    FACE_STEPS.iter().position(|&s| pos.offset(s) == peer)
}

/// 一个面放什么过。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FaceMode {
    #[default]
    Both,
    In,
    Out,
    Closed,
}

impl FaceMode {
    const ALL: [Self; 4] = [Self::Both, Self::In, Self::Out, Self::Closed];

    /// 打包值里某个面的设置。
    pub fn of(faces: u16, face: usize) -> Self {
        Self::ALL[usize::from((faces >> (2 * face)) & 3)]
    }

    pub fn accepts(self) -> bool {
        matches!(self, Self::Both | Self::In)
    }

    pub fn gives(self) -> bool {
        matches!(self, Self::Both | Self::Out)
    }

    /// 扳手点一下换到的下一种。
    pub fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }
}

impl Machine {
    pub fn face_mode(&self, face: usize) -> FaceMode {
        FaceMode::of(self.faces, face)
    }

    pub fn set_face_mode(&mut self, face: usize, mode: FaceMode) {
        if face < FACE_STEPS.len() {
            let shift = 2 * face;
            self.faces = (self.faces & !(3 << shift)) | ((mode as u16) << shift);
        }
    }

    /// 全部面的打包值，供复制设置。
    pub fn faces(&self) -> u16 {
        self.faces
    }

    pub fn set_faces(&mut self, faces: u16) {
        self.faces = faces & 0x0fff;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_cycles_one_face_and_leaves_the_others() {
        let mut faces = 0u16;
        let mut seen = Vec::new();
        let mut mode = FaceMode::Both;
        for _ in 0..4 {
            mode = mode.next();
            seen.push((mode.accepts(), mode.gives()));
        }
        assert_eq!(
            seen,
            [(true, false), (false, true), (false, false), (true, true)]
        );
        faces |= (FaceMode::Closed as u16) << 4;
        assert_eq!(
            FaceMode::ALL[usize::from((faces >> 4) & 3)],
            FaceMode::Closed
        );
        assert_eq!(
            face_toward(BlockPos::new(0, 0, 0), BlockPos::new(0, 1, 0)),
            Some(2)
        );
        assert_eq!(
            face_toward(BlockPos::new(0, 0, 0), BlockPos::new(0, 2, 0)),
            None
        );
    }
}
