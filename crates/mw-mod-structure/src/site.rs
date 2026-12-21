//! 在地形宿主已经拥有的世界上增量复检，无需再造区块或维护一份方块表。
use crate::StructureSnapshot;
use mw_structure::smelter_blueprint::{smelter_block_names, smelter_blueprint_json};
use mw_structure::{Blueprint, Check, Formed, Structures};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, World, WorldEvent};

/// 最小窑体所需的三种方块。
pub const KILN_BLOCKS: [&str; 3] = ["base:kiln_ctrl", "base:kiln_brick", "base:kiln_port"];

/// 单机和无窗口场景使用同一份窑体蓝图。
pub const MINI_KILN: &str = r#"{"id":"base:mini_kiln","controllers":["base:kiln_ctrl"],"cells":[
    {"at":[0,0,0],"blocks":["base:kiln_ctrl"]},
    {"at":[1,0,0],"blocks":["base:kiln_brick"]},
    {"at":[-1,0,0],"blocks":["base:kiln_port"],"port":"power","optional":false}]}"#;

/// 窑体蓝图 JSON（朝北的基准布局，沿 +x 伸出）：
///
/// - 控制器（火膛）在原点，能量口在 -x 一侧，必须有，炉子从它取电；
/// - 炉膛沿 +x 三格：两格耐火砖衬里与一格端盖，上、下与两侧各一圈耐火砖，侧壁中间一格可换成观察窗；
/// - 火膛上方一格砖再往上两格是烟囱，烟囱可空着（可选）。
///
/// 全部是 `base:kiln_brick`，所以只多要砖，不多要新方块。
pub fn kiln_blueprint_json() -> String {
    let at = |a: [i32; 3]| format!("[{},{},{}]", a[0], a[1], a[2]);
    let mut cells = vec![
        r#"{"at":[-1,0,0],"blocks":["base:kiln_port"],"port":"power","optional":false}"#.to_owned(),
    ];
    for a in kiln_bricks() {
        // 侧壁中间一格可换成观察窗（方块表里有才算）。
        let windowed = a[0] == 1 && a[1] == 0 && a[2] != 0;
        let blocks = if windowed {
            r#""base:kiln_brick","?base:shell_window""#
        } else {
            r#""base:kiln_brick""#
        };
        cells.push(format!(r#"{{"at":{},"blocks":[{blocks}]}}"#, at(a)));
    }
    for y in [2, 3] {
        cells.push(format!(
            r#"{{"at":[0,{y},0],"blocks":["base:kiln_brick"],"optional":true}}"#
        ));
    }
    format!(
        r#"{{"id":"base:kiln","controllers":["base:kiln_ctrl"],"cells":[{{"at":[0,0,0],"blocks":["base:kiln_ctrl"]}},{}]}}"#,
        cells.join(",")
    )
}

/// 窑体必须有的耐火砖格（相对控制器，朝北基准）：炉膛三格，加三圈外壁，共 15 格。
pub fn kiln_bricks() -> Vec<[i32; 3]> {
    let mut out = vec![[1, 0, 0], [2, 0, 0], [3, 0, 0]];
    for x in 0..=2 {
        for (dy, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            out.push([x, dy, dz]);
        }
    }
    out
}

/// 冶炼结构蓝图 JSON（暂定布局，见 `mw_structure::smelter_blueprint`）。
/// 方块表缺少蓝图用到的任一方块时返回 `None`，让只装旧方块的宿主照常运行。
pub fn smelter_blueprint(blocks: &dyn BlockRegistry) -> Option<String> {
    smelter_block_names()
        .iter()
        .all(|n| blocks.lookup(n).is_some())
        .then(smelter_blueprint_json)
}

/// 冶炼结构蓝图 JSON 与它用到的全部方块名，给没有方块表的宿主（无窗口宿主）按名字装蓝图。
pub fn smelter_blueprint_parts() -> (String, Vec<String>) {
    (smelter_blueprint_json(), smelter_block_names())
}

/// 从地形重建的结构索引。存档由保存地形的宿主负责。
#[derive(Default)]
pub struct StructureSite(Structures);

impl StructureSite {
    /// 方块名按当前世界的登记顺序解析。
    pub fn new(blocks: &dyn BlockRegistry, blueprints: &[&str]) -> Result<Self, String> {
        let mut site = Self::default();
        for json in blueprints {
            let bp = Blueprint::from_json(json, blocks).map_err(|e| e.to_string())?;
            site.0.add_blueprint(bp);
        }
        Ok(site)
    }

    /// 接入本帧的编辑和区块流入。跨区块的端口比控制器后到时也要刷新旧结果。
    pub fn apply(&mut self, world: &World, events: &[WorldEvent]) -> bool {
        let mut changed = false;
        let mut reload = Vec::new();
        for event in events {
            if let WorldEvent::ChunkLoaded(chunk) = *event {
                for pos in self.0.controllers() {
                    if let Some(id) = world.block(pos) {
                        reload.push(WorldEvent::BlockChanged {
                            pos,
                            old: id,
                            new: id,
                        });
                    }
                }
                changed |= !self.0.scan_chunk(world, chunk).is_empty();
            }
        }
        changed |= !self.0.on_events(world, events).is_empty();
        changed | !self.0.on_events(world, &reload).is_empty()
    }

    /// 指定控制器上次增量检查的结果。
    pub fn formed(&self, pos: BlockPos) -> bool {
        matches!(self.0.state(pos), Some(Check::Formed(_)))
    }

    /// 指定控制器当前成形的结构：段数与端口位置；未成形返回 `None`。
    pub fn formed_info(&self, pos: BlockPos) -> Option<Formed> {
        match self.0.state(pos) {
            Some(Check::Formed(f)) => Some(f.clone()),
            _ => None,
        }
    }

    /// 当前成形的全部结构：控制器位置与它占的全部格。宿主拿它登记整体模型。
    pub fn formed_cells(&self) -> Vec<(BlockPos, Vec<BlockPos>)> {
        self.0
            .controllers()
            .filter_map(|p| self.formed_info(p).map(|f| (p, f.cells)))
            .collect()
    }

    /// 已跑过的结构检查次数，只增不减：值没变就说明成形情况没变。
    pub fn checks_run(&self) -> u64 {
        self.0.checks_run()
    }

    /// 本索引不独立持有任何方块，因此 blocks 为零。
    pub fn snapshot(&self) -> StructureSnapshot {
        StructureSnapshot {
            formed: self.0.controllers().filter(|&p| self.formed(p)).count(),
            tracked: self.0.controllers().count(),
            checks_run: self.0.checks_run(),
            blocks: 0,
        }
    }
}
