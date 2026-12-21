//! 立体场景控件：可旋转、带分层滑块与标注，用来展示大型结构的搭法。

/// 挂在某一层某个格子上的标注。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    /// 所在层，从 0 起，自下而上。
    pub layer: u32,
    /// 层内格坐标。
    pub x: i32,
    /// 层内格坐标。
    pub z: i32,
    /// 标注文字。
    pub text: String,
}

/// 一个场景的层数与标注。方块布局来自结构数据，由渲染接线读取。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scene {
    /// 总层数。
    pub layers: u32,
    /// 全部标注。
    pub notes: Vec<Note>,
}

impl Scene {
    /// 分层滑块的取值范围上限：显示的层数最多等于总层数。
    pub fn clamp_slider(&self, shown: u32) -> u32 {
        shown.min(self.layers)
    }

    /// 滑块显示到第 `shown` 层（含下面全部层）时可见的标注，保持原顺序。
    pub fn visible_notes(&self, shown: u32) -> Vec<&Note> {
        let n = self.clamp_slider(shown);
        self.notes.iter().filter(|x| x.layer < n).collect()
    }
}

/// 旋转视角：偏航角以度计，`delta` 可为负，结果落在 0..360。
pub fn rotate_yaw(yaw: u32, delta: i32) -> u32 {
    (i64::from(yaw) + i64::from(delta)).rem_euclid(360) as u32
}
