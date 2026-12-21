//! 监控探头的宿主入口：设置、通电、读视图与取破坏告警，单机与服务端共用。
//!
//! 探头是站点宿主托管的站点（`mw-mod-camera`），设置走统一的设置命令（[`mw_mod_factory::Kind::Configure`]），
//! 文本是 `camera:` 开头的一行。电量由宿主按电网状态喂入 [`FactoryState::set_camera_power`]。

use crate::FactoryState;
use mw_mod_camera::{parse_spec, CameraSnapshot, CameraView, Lost, CAMERA_ID};
use mw_world::BlockPos;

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

    /// 喂入探头的通电状态，时刻取站点世界的游戏时钟。断电不改最后画面时刻。
    pub fn set_camera_power(&mut self, pos: BlockPos, on: bool) -> Result<(), String> {
        let now = self.sites.as_ref().ok_or("没有站点宿主")?.now_ms();
        self.camera_command(pos, "power", &format!("{} {now}", u8::from(on)))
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
