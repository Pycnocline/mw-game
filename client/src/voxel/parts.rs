//! 会动部件的合批画法：形状只上传一次，每帧只给每个部件一份姿态。
//!
//! 场景层填好 [`PartFrame`]，图形后端照着画，不认识机器，也不知道谁在动。

/// 一个部件这一帧的姿态和受光。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartInstance {
    /// 形状坐标到世界坐标的变换，按行存前三行。
    pub rows: [[f64; 4]; 3],
    /// 方块光与天光，0..=255。
    pub light: [u8; 2],
}

/// 一个 [`PartInstance`] 上传时的字节数。
pub const PART_BYTES: usize = 52;

impl PartInstance {
    /// 上传布局：三行小端单精度浮点（须先减去渲染原点），再是两份光照和两字节空位。
    pub fn to_bytes(&self) -> [u8; PART_BYTES] {
        let mut out = [0; PART_BYTES];
        for (slot, v) in out.chunks_exact_mut(4).zip(self.rows.iter().flatten()) {
            slot.copy_from_slice(&(*v as f32).to_le_bytes());
        }
        out[48..50].copy_from_slice(&self.light);
        out
    }
}

/// 同一形状的一段连续实例：先是只投影子的，再是看得见又投影子的，最后是只看得见的。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PartRun {
    /// 形状编号，即上传形状时的下标。
    pub shape: u32,
    pub first: u32,
    /// 前多少个在画面外，只画进阴影图。
    pub hidden: u32,
    /// 前多少个投影子，不少于 `hidden`。
    pub casts: u32,
    pub count: u32,
}

/// 一帧里全部会动的部件。
#[derive(Clone, Debug, Default)]
pub struct PartFrame {
    pub instances: Vec<PartInstance>,
    pub runs: Vec<PartRun>,
    /// 实例排列的指纹。相邻两帧相同，说明同一位置还是同一个部件，可以据此算运动。
    pub order: u64,
}

impl PartFrame {
    pub fn is_empty(&self) -> bool {
        self.instances.is_empty()
    }

    /// 有没有部件要画进阴影图。
    pub fn casts(&self) -> bool {
        self.runs.iter().any(|r| r.casts > 0)
    }

    pub fn clear(&mut self) {
        self.instances.clear();
        self.runs.clear();
        self.order = 0;
    }
}
