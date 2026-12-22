//! 在地形宿主已经拥有的世界上增量复检，无需再造区块或维护一份方块表。
use crate::StructureSnapshot;
use mw_structure::power_plants::hall_cells;
use mw_structure::smelter_blueprint::{smelter_block_names, smelter_blueprint_json};
use mw_structure::star_forge_blueprint::star_forge_blueprint;
use mw_structure::{Blueprint, Check, Formed, Remembered, Shape, Structures};
use mw_world::{BlockId, BlockPos, BlockRegistry, ChunkPos, World, WorldEvent, AIR};
use std::collections::BTreeSet;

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

fn loaded(event: &WorldEvent) -> Option<ChunkPos> {
    match *event {
        WorldEvent::ChunkLoaded(c) => Some(c),
        _ => None,
    }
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

    /// 装上恒星熔炉蓝图；方块表缺它用到的方块时不装。十一万格，不走 JSON。
    pub fn add_star_forge(&mut self, blocks: &dyn BlockRegistry) {
        if let Some(forge) = star_forge_blueprint(blocks) {
            self.add_blueprint(forge);
        }
    }

    /// 追加一张在代码里建好的蓝图（格数太多、不走 JSON 的巨构用）。要在读档恢复之前调。
    pub fn add_blueprint(&mut self, blueprint: Blueprint) {
        self.0.add_blueprint(blueprint);
    }

    /// 接入本帧的编辑和区块流入流出，返回成形情况是否有变化。跨区块的端口比控制器后到时也要刷新旧结果。
    ///
    /// 事件要完整。宿主滤掉了纯地形区块的，用 [`Self::apply_filtered`]。
    pub fn apply(&mut self, world: &World, events: &[WorldEvent]) -> bool {
        let before = self.0.changes();
        let mut loaded = Vec::new();
        for event in events {
            match *event {
                WorldEvent::ChunkLoaded(chunk) => loaded.push(chunk),
                WorldEvent::ChunkUnloaded(chunk) => self.0.on_chunk_unloaded(world, chunk),
                WorldEvent::BlockChanged { .. } => {}
            }
        }
        self.0.on_chunks_loaded(world, &loaded);
        self.0.on_events(world, events);
        self.0.changes() != before
    }

    /// 同 [`Self::apply`]，`events` 已滤掉纯地形区块的流入，`all` 是滤之前的完整事件。
    ///
    /// 被滤掉的区块不当场触发重查，只记下来：结构的可空格可能落在里面，
    /// 下次有别的区块流入或附近有编辑时，碰得到它的结构要一并重查。
    pub fn apply_filtered(
        &mut self,
        world: &World,
        events: &[WorldEvent],
        all: &[WorldEvent],
    ) -> bool {
        let given: BTreeSet<ChunkPos> = events.iter().filter_map(loaded).collect();
        let mut events = events.to_vec();
        for chunk in all.iter().filter_map(loaded) {
            if given.contains(&chunk) {
                continue;
            }
            if self.0.remembers(chunk) {
                // 成形结构有格子在里面，回来的样子可能不同，当场核对。
                events.push(WorldEvent::ChunkLoaded(chunk));
            } else {
                self.0.defer_chunk(chunk);
            }
        }
        self.apply(world, &events)
    }

    /// 补上记忆的世界：区块不在场时，成形结构的格子按最后的样子回答。
    /// 按 [`Self::formed_info`] 读部件的下游都要用它，不能直接读世界。
    pub fn view<'a>(&'a self, world: &'a World) -> Remembered<'a> {
        self.0.view(world)
    }

    /// 全部成形结构的形状，供宿主存档。
    pub fn shapes(&self) -> impl Iterator<Item = Shape> + '_ {
        self.0.shapes()
    }

    /// 读档时接回成形结构，见 [`Structures::recall`]。返回接回来的控制器与它的方块。
    pub fn recall<E>(
        &mut self,
        shapes: &[Shape],
        read: impl FnMut(&[BlockPos]) -> Result<Vec<Option<BlockId>>, E>,
    ) -> Result<Vec<(BlockPos, BlockId)>, E> {
        self.0.recall(shapes, read)
    }

    /// 指定控制器上次增量检查的结果。
    pub fn formed(&self, pos: BlockPos) -> bool {
        matches!(self.0.state(pos), Some(Check::Formed(_)))
    }

    /// 这种方块是不是某张蓝图的控制器。
    pub fn is_controller(&self, block: BlockId) -> bool {
        self.0.is_controller(block)
    }

    /// 未成形控制器的逐格清单，见 [`Structures::plan`]。
    pub fn plan(&self, pos: BlockPos) -> Option<Vec<crate::PlanCell>> {
        self.0.plan(pos)
    }

    /// 控制器外面配套厂房的逐格图，已按设备的朝向摆好，不含设备自己的格子；
    /// 要挖空的格子写空气。设备没有配套厂房、方块表缺它的方块时返回 `None`。
    pub fn hall_cells(
        &self,
        pos: BlockPos,
        blocks: &dyn BlockRegistry,
    ) -> Option<Vec<(BlockPos, BlockId)>> {
        let blueprint = self.0.blueprint_of(pos)?;
        let facing = match self.0.state(pos)? {
            Check::Formed(f) => f.facing,
            Check::Broken(r) => r.facing,
        };
        let device: BTreeSet<[i32; 3]> = blueprint.cells.iter().map(|c| c.at).collect();
        hall_cells(&blueprint.id)?
            .into_iter()
            .filter(|(at, _)| *at != [0; 3] && !device.contains(at))
            .map(|(at, block)| {
                let id = block.map_or(Some(AIR), |name| blocks.lookup(name))?;
                Some((pos.offset(facing.rotate(at)), id))
            })
            .collect()
    }

    /// 这种控制器外面有没有配套厂房可搭。
    pub fn has_hall(&self, controller: BlockId) -> bool {
        let blueprint = self.0.blueprint_by(controller);
        blueprint.is_some_and(|b| hall_cells(&b.id).is_some())
    }

    /// 指定控制器当前成形的结构：段数与端口位置；未成形返回 `None`。
    pub fn formed_info(&self, pos: BlockPos) -> Option<Formed> {
        match self.0.state(pos) {
            Some(Check::Formed(f)) => Some(f.clone()),
            _ => None,
        }
    }

    /// 跟踪着的全部控制器位置，成形与否都在内。
    pub fn controllers(&self) -> impl Iterator<Item = BlockPos> + '_ {
        self.0.controllers()
    }

    /// 成形结构的朝向；不拷贝它的格子清单，巨构用这个。
    pub fn formed_facing(&self, pos: BlockPos) -> Option<mw_structure::Facing> {
        match self.0.state(pos) {
            Some(Check::Formed(f)) => Some(f.facing),
            _ => None,
        }
    }

    /// 按某张蓝图跟踪着的控制器：位置、朝向、是否成形。没成形时朝向取最接近成形的那个。
    pub fn tracked_of<'a>(
        &'a self,
        id: &'a str,
    ) -> impl Iterator<Item = (BlockPos, mw_structure::Facing, bool)> + 'a {
        self.0.controllers().filter_map(move |pos| {
            if self.0.blueprint_of(pos)?.id != id {
                return None;
            }
            match self.0.state(pos)? {
                Check::Formed(f) => Some((pos, f.facing, true)),
                Check::Broken(r) => Some((pos, r.facing, false)),
            }
        })
    }

    /// 当前成形的全部结构：控制器位置与它占的全部格。宿主拿它登记整体模型。
    pub fn formed_cells(&self) -> Vec<(BlockPos, Vec<BlockPos>)> {
        self.0
            .controllers()
            .filter_map(|p| self.formed_info(p).map(|f| (p, f.cells)))
            .collect()
    }

    /// 成形情况的变化次数，只增不减：值没变就说明控制器没有增减、成形结果也没变。
    pub fn changes(&self) -> u64 {
        self.0.changes()
    }

    /// 已跑过的结构检查次数，只增不减，供性能核对。判断有没有变化请用 [`Self::changes`]。
    pub fn checks_run(&self) -> u64 {
        self.0.checks_run()
    }

    /// 本索引不独立持有任何方块，因此 blocks 为零。
    pub fn snapshot(&self) -> StructureSnapshot {
        StructureSnapshot {
            formed: self.0.formed_count(),
            tracked: self.0.tracked_count(),
            checks_run: self.0.checks_run(),
            blocks: 0,
        }
    }
}
