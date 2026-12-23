//! 哪些机器有自己的造型、占几格。造型本身在材质包里，这里只定玩法要用的格子。
//!
//! 主格在正面那一排、最底层、中间一列。尺寸是朝北时的东西、上下、南北格数，
//! 和材质包里同一台机器的造型一致（客户端的测试核对）。
//! 格子逐层画在 `data/bodies/`，每个主题一个文件，由 `tools/gen_bodies.py` 照造型算出来；
//! `build.rs` 把整个目录编进来，加一个主题不用登记。

use crate::machine_shapes::hull_of;
use mw_world::{BlockDef, BlockId, BlockRegistry, Registry};
use std::sync::OnceLock;

/// `data/bodies/` 下全部文件的内容，按文件名接在一起。每种造型一行“方块名…… 东西 上下 南北”，
/// 再从底层起逐层画，北在上，`#` 是占着的格子，层间空一行。
const DRAWN: &str = include_str!(concat!(env!("OUT_DIR"), "/bodies.txt"));

/// 一台整机占的地方。
pub struct Hull {
    /// 方块名，不带 `base:`。
    pub block: &'static str,
    /// 朝北时的东西、上下、南北格数。
    pub size: [i32; 3],
    /// 占着的格子，从西、下、北角数起。
    taken: Vec<[i32; 3]>,
    /// 切好的外形。头一次登记时切，之后每个登记表共用一份。
    shape: OnceLock<Option<mw_world::Hull>>,
}

/// 有造型的机器。
pub fn hulls() -> &'static [Hull] {
    static HULLS: OnceLock<Vec<Hull>> = OnceLock::new();
    HULLS.get_or_init(|| read(DRAWN))
}

impl Hull {
    /// 主格从西、下、北角数起的位置。
    pub fn home(&self) -> [i32; 3] {
        [self.size[0] / 2, 0, 0]
    }

    /// 主格以外要占的格子，相对主格。
    pub fn cells(&self) -> Vec<[i32; 3]> {
        let home = self.home();
        let others = self.taken.iter().filter(|c| **c != home);
        others
            .map(|c| std::array::from_fn(|i| c[i] - home[i]))
            .collect()
    }
}

/// 读分层图。图由脚本生成，读不懂的标题连同它的图一起跳过，测试会查出来。
fn read(text: &'static str) -> Vec<Hull> {
    let mut out = Vec::new();
    let mut lines = text.lines().filter(|l| !l.is_empty());
    while let Some(head) = lines.next() {
        let mut words: Vec<_> = head.split(' ').collect();
        let sizes = words.split_off(words.len().saturating_sub(3));
        let sizes: Vec<i32> = sizes.iter().filter_map(|n| n.parse().ok()).collect();
        let Ok(size) = <[i32; 3]>::try_from(sizes) else {
            continue;
        };
        let [_, h, d] = size;
        let rows = (0..).zip(lines.by_ref().take((h * d) as usize));
        let taken: Vec<[i32; 3]> = rows
            .flat_map(|(n, row)| {
                let marks = (0..).zip(row.bytes()).filter(|(_, c)| *c == b'#');
                marks.map(move |(x, _)| [x, n / d, n % d])
            })
            .collect();
        out.extend(words.into_iter().map(|block| Hull {
            block,
            size,
            taken: taken.clone(),
            shape: OnceLock::new(),
        }));
    }
    out
}

/// 只登记有造型的机器，已有的跳过。服务端的规则表用它认出整机的每一格。
pub fn register_hulls(reg: &mut Registry) -> Result<(), String> {
    for hull in hulls() {
        let name = format!("base:{}", hull.block);
        if reg.lookup(&name).is_none() {
            let def = BlockDef {
                usable: true,
                ..BlockDef::solid(&name, 1)
            };
            register_machine(reg, def)?;
        }
    }
    Ok(())
}

/// 登记一台机器的方块：有造型的占好它的格子并带四个朝向，其余照普通方块登记。
pub fn register_machine(reg: &mut Registry, def: BlockDef) -> Result<BlockId, String> {
    let key = def.name.strip_prefix("base:").unwrap_or(&def.name);
    match hulls().iter().find(|h| h.block == key) {
        Some(hull) => {
            let cut = || hull_of(hull.block, hull.home(), &hull.taken);
            let shape = hull.shape.get_or_init(cut).clone();
            reg.register_body(BlockDef { hull: shape, ..def }, &hull.cells())
        }
        None => reg.register(def),
    }
}
