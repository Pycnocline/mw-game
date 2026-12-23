//! 分拣管与管线设置的会话入口：窗口读写入口过滤与分拣名单。
//!
//! 设置文本的编码与规则在 `mw_mod_factory::op` 和 `Industry::configure`，这里只转交，
//! 单机与联机共用同一套文本。

use crate::game::VoxelGame;

/// 面件与直插方块设置窗口的会话入口。
pub mod cover;
use mw_world::{BlockPos, BlockRegistry};

const NEIGHBOURS: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

impl VoxelGame {
    /// 分拣管有几个出口：相邻的物品管格数减去一个入口，至少 1。
    /// 只读方块表和本机世界，联机时没有本机工厂线也能算。
    pub fn sorter_exits(&self, p: BlockPos) -> usize {
        let blocks = mw_logistics::conduit::ConduitBlocks::from_registry(self.registry());
        let pipes = NEIGHBOURS
            .iter()
            .filter(|d| {
                self.block(p.offset(**d))
                    .and_then(|b| blocks.get(b))
                    .is_some_and(|(f, _)| f == mw_logistics::conduit::Family::ItemPipe)
            })
            .count();
        pipes.saturating_sub(1).max(1)
    }

    /// 这一格是不是筛管：窗口只有入口过滤一行，名单可到 9 项。
    pub fn is_filter_pipe(&self, p: BlockPos) -> bool {
        self.registry()
            .lookup("base:pipe_filter")
            .is_some_and(|id| self.block(p) == Some(id))
    }

    /// 这一格是不是调度节点：右键开调度节点页而不是名单页。
    pub fn is_route_node(&self, p: BlockPos) -> bool {
        self.block(p)
            .and_then(|id| self.registry().def(id))
            .is_some_and(|d| matches!(d.name.as_str(), "base:route_node" | "base:route_desk_block"))
    }

    /// 请求桌自带请求台，联机客户端也可以从方块表识别。
    pub fn is_route_desk(&self, p: BlockPos) -> bool {
        self.registry()
            .lookup("base:route_desk_block")
            .is_some_and(|id| self.block(p) == Some(id))
    }

    /// 这一格是不是工厂控制器：右键开程序窗口。
    pub fn is_controller(&self, p: BlockPos) -> bool {
        self.registry()
            .lookup("base:controller")
            .is_some_and(|id| self.block(p) == Some(id))
    }

    pub(crate) fn opens_pipe_settings(&self, p: BlockPos) -> bool {
        self.is_route_node(p)
            || self.is_controller(p)
            || self.is_filter_pipe(p)
            || self.inline_device(p).is_some()
            || self
                .registry()
                .lookup("base:pipe_sorter")
                .is_some_and(|id| self.block(p) == Some(id))
    }

    /// 调度节点不含扩位件的模块位数。
    pub fn route_slots(&self) -> usize {
        mw_mod_logistics::site::BASE_SLOTS
    }

    /// 一格管件现有的设置文本：第一行入口过滤，之后每个设过的出口一行。
    pub fn pipe_config(&mut self, p: BlockPos) -> Vec<String> {
        self.industry().map_or_else(Vec::new, |i| i.config_of(p))
    }

    /// 给一格管件设置 `spec`。整盘程序须经 `configure_held` 从手持盘载入，面件须经 `configure_held` 核对背包。
    pub fn configure_pipe(&mut self, p: BlockPos, spec: &str) -> Result<(), String> {
        if mw_actions::factory::is_disk_program(spec) {
            return Err("程序内容必须取自手持盘".into());
        }
        if mw_actions::factory::is_cover_spec(spec) {
            return Err("面件设置须经背包核对".into());
        }
        self.industry()
            .ok_or_else(|| "工厂包未启用".to_owned())?
            .configure(p, spec)
    }
}
