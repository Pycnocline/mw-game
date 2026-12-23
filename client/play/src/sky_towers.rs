//! 双塔天桥的蓝图和建在哪。摆方块在 `mw-showcase`，视距外的轮廓在 `spaces::landmark`。
//!
//! 造型数据由 `tools/gen_sky_towers.py` 生成：`= 方块名` 之后每行是一个长方体的两角
//! `x y z x y z`，相对建造原点，y=0 是地面那一层。

#[cfg(feature = "factory")]
use crate::game::VoxelGame;
use mw_runtime::StateStore;
use mw_world::BlockPos;

/// 蓝图原文。
pub const DATA: &str = include_str!("../data/sky_towers.txt");
/// 存档域：每座塔的建造原点，一行一个 `x y z`。
const DOMAIN: &str = "sky_towers";

/// 蓝图里的全部方块：相对原点的坐标和不带命名空间的方块名。
#[cfg(feature = "factory")]
pub(crate) fn cells() -> impl Iterator<Item = ([i32; 3], &'static str)> {
    let mut name = "";
    let boxes = DATA.lines().filter_map(move |line| {
        if let Some(block) = line.strip_prefix("= ") {
            name = block;
        }
        let n: Vec<i32> = line.split(' ').filter_map(|v| v.parse().ok()).collect();
        <[i32; 6]>::try_from(n).ok().map(|n| (name, n))
    });
    boxes.flat_map(|(name, [x0, y0, z0, x1, y1, z1])| {
        (x0..=x1).flat_map(move |x| {
            (y0..=y1).flat_map(move |y| (z0..=z1).map(move |z| ([x, y, z], name)))
        })
    })
}

pub(crate) fn open(store: &mut dyn StateStore) -> Result<Vec<BlockPos>, String> {
    let read = store.read_state(DOMAIN).map_err(|e| e.to_string())?;
    let text = String::from_utf8(read.unwrap_or_default()).map_err(|e| e.to_string())?;
    let origin = |line: &str| {
        let n: Vec<i64> = line.split(' ').filter_map(|v| v.parse().ok()).collect();
        match n[..] {
            [x, y, z] => Ok(BlockPos::new(x as _, y as _, z as _)),
            _ => Err(format!("存档里双塔天桥的位置读不出：{line}")),
        }
    };
    text.lines().map(origin).collect()
}

pub(crate) fn save(towers: &[BlockPos], store: &mut dyn StateStore) -> Result<(), String> {
    if towers.is_empty() {
        return Ok(());
    }
    let lines = towers.iter().map(|p| format!("{} {} {}\n", p.x, p.y, p.z));
    let text: String = lines.collect();
    let written = store.write_state(DOMAIN, text.as_bytes());
    written.map_err(|e| e.to_string())
}

#[cfg(feature = "factory")]
impl VoxelGame {
    /// 记下当前维度在 `at` 建好了一座双塔天桥：随存档保存，走远了照蓝图画轮廓。
    pub fn found_sky_towers(&mut self, at: BlockPos) {
        self.dim.spaces.add_tower(at);
    }
}
