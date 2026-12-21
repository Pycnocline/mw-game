//! 监控探头的宿主入口：设置、通电、读视图与取破坏告警，单机与服务端共用。
//!
//! 探头是站点宿主托管的站点（`mw-mod-camera`），设置走统一的设置命令（[`mw_mod_factory::Kind::Configure`]），
//! 文本是 `camera:` 开头的一行。电量由工厂推进时按电网分配结果喂入（见 `camera_power`）。朝向同时体现在方块的状态变体上，
//! 设置改了朝向后由 [`FactoryState::take_block_edits`] 换方块。

use crate::FactoryState;
use mw_mod_camera::{
    encode_spec, parse_spec, CameraSnapshot, CameraView, Lost, Spec, CAMERA_ID, FACINGS,
};
use mw_world::{BlockAccess, BlockId, BlockPos, World};

impl FactoryState {
    /// 该格是不是探头。
    pub fn camera_at(&self, pos: BlockPos) -> Option<CameraView> {
        let sites = self.sites.as_ref()?;
        sites
            .snapshot::<CameraSnapshot>()?
            .get(&mw_runtime::BlockPos::new(pos.x, pos.y, pos.z))
            .map(|v| (**v).clone())
    }

    /// 这格探头能否接受设置 `spec`，不改任何状态；拒绝条件与 [`FactoryState::camera_configure`] 一致。
    pub fn camera_configurable(&self, pos: BlockPos, spec: &str) -> bool {
        matches!(parse_spec(spec), Some(Ok(_))) && self.camera_at(pos).is_some()
    }

    /// 给一格探头设置朝向、视距与名称。
    pub fn camera_configure(&mut self, pos: BlockPos, spec: &str) -> Result<(), String> {
        if !self.camera_configurable(pos, spec) {
            return Err(format!("{pos:?} 不是探头或设置无效"));
        }
        self.camera_command(pos, "config", spec)
    }

    /// 喂入探头的通电状态。通电时 `at_ms` 是这次通电的时刻，断电时是最后一次有电的时刻。
    pub(crate) fn set_camera_power(
        &mut self,
        pos: BlockPos,
        on: bool,
        at_ms: u64,
    ) -> Result<(), String> {
        self.camera_command(pos, "power", &format!("{} {at_ms}", u8::from(on)))
    }

    /// 全部探头的位置与视图，按位置排序。
    pub fn cameras(&self) -> Vec<(BlockPos, CameraView)> {
        let Some(views) = self
            .sites
            .as_ref()
            .and_then(|s| s.snapshot::<CameraSnapshot>())
        else {
            return Vec::new();
        };
        views
            .iter()
            .map(|(p, v)| (BlockPos::new(p.x, p.y, p.z), (**v).clone()))
            .collect()
    }

    /// 右键探头：朝向按北、东、南、西、上、下轮换。不是探头返回 `false`。
    pub fn rotate_camera(&mut self, pos: BlockPos) -> Result<bool, String> {
        let Some(view) = self.camera_at(pos) else {
            return Ok(false);
        };
        let spec = Spec {
            facing: Some((view.facing + 1) % FACINGS),
            ..Spec::default()
        };
        self.camera_command(pos, "config", &encode_spec(&spec))?;
        Ok(true)
    }

    /// 方块朝向与探头设置不一致的格子该换成哪个变体。
    pub(crate) fn camera_block_edits(&self, world: &World) -> Vec<(BlockPos, BlockId)> {
        let Some(sites) = &self.sites else {
            return Vec::new();
        };
        self.cameras()
            .into_iter()
            .filter_map(|(pos, view)| {
                let now = world.block(pos)?;
                let want = sites.variant_of(now, view.facing)?;
                (want != now).then_some((pos, want))
            })
            .collect()
    }

    /// 取走自上次以来被破坏或拆掉的探头，按发生顺序。
    pub fn take_camera_alerts(&mut self) -> Vec<(BlockPos, Lost)> {
        let Some(sites) = self.sites.as_mut() else {
            return Vec::new();
        };
        let (mine, rest): (Vec<_>, Vec<_>) = sites
            .take_dismantled()
            .into_iter()
            .partition(|d| d.target == CAMERA_ID);
        // 不是探头的回执原样放回，留给别的站点类型取。
        sites.restore_dismantled(rest);
        mine.into_iter()
            .filter_map(|d| Lost::decode(&d.receipt).map(|l| (d.pos, l)))
            .collect()
    }

    fn camera_command(&mut self, pos: BlockPos, op: &str, args: &str) -> Result<(), String> {
        let sites = self.sites.as_mut().ok_or("没有站点宿主")?;
        sites.command(CAMERA_ID, op, pos, args).map(drop)
    }
}
