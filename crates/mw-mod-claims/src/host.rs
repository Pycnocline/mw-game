//! 独立宿主（如服务端或无存档目录的单机测试）直接持有的领地状态包装。
//! 复用 [`Claims`] 的命令、权限检查与编解码格式，避免在宿主复制领地规则。

use super::{Claims, ClaimsSnapshot};
use mw_claims::{Action, ClaimRect, PlayerId, Registry, TeamId, Verdict};
use mw_runtime::{Reader, System, Writer};
use mw_world::BlockPos;

/// 独立宿主保存领地状态的存档域名。
pub const STATE_DOMAIN: &str = "claims_state";

const STATE_MAGIC: u32 = 0x314d_4c43; // "CLM1"

/// 不依赖 `mw_runtime::World` 元数据的领地状态宿主包装。
#[derive(Default)]
pub struct ClaimsHost {
    inner: Claims,
}

impl ClaimsHost {
    /// 从存档字节恢复；缺失时返回空状态，损坏或版本不符时报错拒绝打开。
    pub fn open(bytes: Option<&[u8]>) -> Result<Self, String> {
        let Some(bytes) = bytes else {
            return Ok(Self::default());
        };
        let mut r = Reader::new(bytes);
        if r.u32()? != STATE_MAGIC {
            return Err("领地状态魔数无效".into());
        }
        let version = r.u32()?;
        let payload = r.bytes()?;
        if !r.is_empty() {
            return Err("多余的领地状态字节".into());
        }
        let inner = Claims::default().restore(version, payload)?;
        Ok(Self { inner })
    }

    /// 编码为带魔数与版本的存档字节。
    pub fn save(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u32(STATE_MAGIC)
            .u32(self.inner.version())
            .bytes(&self.inner.save());
        w.finish()
    }

    /// 以指定玩家身份执行一条领地命令，复用 [`Claims`] 的全部规则校验。
    pub fn apply(&mut self, player: PlayerId, now_ms: u64, line: &str) -> Result<Vec<u8>, String> {
        self.inner.command_as(player, now_ms, line.as_bytes())
    }

    /// 只读权限表，供宿主检查放置、破坏与地图图层。
    pub fn permissions(&self) -> &Registry {
        &self.inner.permissions
    }

    /// 克隆一份与 `mw_runtime::World::snapshot` 同构的只读快照。
    pub fn snapshot(&self) -> ClaimsSnapshot {
        self.inner.snapshot()
    }

    /// 某个玩家在网页地图上可见的领地矩形（方块坐标，仅含本队与公开领地）。
    pub fn visible_claims(&self, viewer: PlayerId) -> Vec<ClaimRect> {
        self.inner.permissions.visible_claims(viewer)
    }

    /// 全部领地与归属队伍/公开标志，供网关按查询者实时过滤。
    pub fn all_claims(&self) -> Vec<(TeamId, bool, ClaimRect)> {
        self.inner.permissions.all_claims()
    }

    /// 全部 `(玩家编号, 队伍编号)` 映射。
    pub fn memberships(&self) -> Vec<(PlayerId, TeamId)> {
        self.inner.permissions.memberships()
    }

    /// 某玩家在指定方块坐标上能否执行放置或破坏操作（未圈区块允许）。
    pub fn can_edit(&self, player: PlayerId, pos: BlockPos) -> bool {
        self.inner.permissions.check(player, pos, Action::Place) == Verdict::Allow
            && self.inner.permissions.check(player, pos, Action::Break) == Verdict::Allow
    }
}
