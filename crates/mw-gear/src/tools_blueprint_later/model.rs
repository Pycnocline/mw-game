//! 文本蓝图与选区扫描。

use mw_coord::{coord, Coord};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 当前蓝图格式版本；扫描器写入，读取时高于它的版本被拒绝。
pub const FORMAT_VERSION: u32 = 1;

/// 蓝图读写错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlueprintError {
    /// 文本不是合法蓝图。
    Parse(String),
    /// 格式版本高于本版本支持。
    NewerVersion(u32),
    /// 格数与尺寸、朝向表或方块表不一致。
    Shape,
}

/// 文本蓝图：尺寸、方块表、每格编号与可选机器配置。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Blueprint {
    /// 格式版本。
    pub version: u32,
    /// 蓝图名称。
    pub name: String,
    /// 原作者；队伍共享时保持不变。
    pub author: String,
    /// 尺寸 `[x, y, z]`。
    pub size: [u32; 3],
    /// 方块表，编号 `i + 1` 对应 `palette[i]`。
    pub palette: Vec<String>,
    /// 每格编号，0 为空；顺序 x 最快、再 z、再 y。
    pub cells: Vec<u16>,
    /// 每格朝向 0..=3，与 `cells` 等长。
    pub facings: Vec<u8>,
    /// 可选机器配置：格下标到配置文本。
    pub configs: BTreeMap<u32, String>,
}

impl Blueprint {
    /// 格下标；越界返回 `None`。
    pub fn index(&self, p: [u32; 3]) -> Option<usize> {
        let [sx, sy, sz] = self.size;
        (p[0] < sx && p[1] < sy && p[2] < sz).then(|| ((p[1] * sz + p[2]) * sx + p[0]) as usize)
    }

    /// 某格的方块 id，空格为 `None`。
    pub fn block_at(&self, p: [u32; 3]) -> Option<&str> {
        let n = self.cells[self.index(p)?];
        (n > 0).then(|| self.palette[n as usize - 1].as_str())
    }

    /// 序列化成文本。
    pub fn to_text(&self) -> String {
        serde_json::to_string(self).expect("蓝图可序列化")
    }

    /// 从文本读取并校验。
    pub fn from_text(text: &str) -> Result<Blueprint, BlueprintError> {
        let bp: Blueprint =
            serde_json::from_str(text).map_err(|e| BlueprintError::Parse(e.to_string()))?;
        if bp.version > FORMAT_VERSION {
            return Err(BlueprintError::NewerVersion(bp.version));
        }
        let n = bp.size.iter().map(|&v| v as usize).product::<usize>();
        let ok = bp.cells.len() == n
            && bp.facings.len() == n
            && bp.facings.iter().all(|&f| f < 4)
            && bp.cells.iter().all(|&c| (c as usize) <= bp.palette.len());
        if ok {
            Ok(bp)
        } else {
            Err(BlueprintError::Shape)
        }
    }
}

/// 两个标记框出的选区（含两端）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selection {
    /// 最小角。
    pub min: [Coord; 3],
    /// 最大角。
    pub max: [Coord; 3],
}

impl Selection {
    /// 由两个标记点得到选区，顺序无关。
    pub fn from_markers(a: [Coord; 3], b: [Coord; 3]) -> Selection {
        Selection {
            min: [a[0].min(b[0]), a[1].min(b[1]), a[2].min(b[2])],
            max: [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])],
        }
    }

    /// 选区尺寸。
    pub fn size(&self) -> [u32; 3] {
        [0, 1, 2].map(|i| (self.max[i] - self.min[i] + 1) as u32)
    }

    /// 扫描选区保存成蓝图；`world` 给出某位置的（方块 id，朝向），空气返回 `None`。
    pub fn scan<F>(&self, name: &str, author: &str, world: F) -> Blueprint
    where
        F: Fn([Coord; 3]) -> Option<(String, u8)>,
    {
        let [sx, sy, sz] = self.size();
        let mut palette: Vec<String> = Vec::new();
        let (mut cells, mut facings) = (Vec::new(), Vec::new());
        for y in 0..sy as i32 {
            for z in 0..sz as i32 {
                for x in 0..sx as i32 {
                    let at = [
                        self.min[0] + coord(x),
                        self.min[1] + coord(y),
                        self.min[2] + coord(z),
                    ];
                    match world(at) {
                        Some((id, f)) => {
                            let i = palette.iter().position(|p| *p == id).unwrap_or_else(|| {
                                palette.push(id);
                                palette.len() - 1
                            });
                            cells.push(i as u16 + 1);
                            facings.push(f % 4);
                        }
                        None => {
                            cells.push(0);
                            facings.push(0);
                        }
                    }
                }
            }
        }
        Blueprint {
            version: FORMAT_VERSION,
            name: name.to_owned(),
            author: author.to_owned(),
            size: [sx, sy, sz],
            palette,
            cells,
            facings,
            configs: BTreeMap::new(),
        }
    }
}
