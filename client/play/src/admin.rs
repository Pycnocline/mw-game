//! 世界级运行控制与传送执行：世界出生点（`WorldMeta::spawn`）、传送落点等待与抬升、
//! 世界种子、生成器版本钉选、飞行许可和移速倍率。
//!
//! 职责边界（#1050）：
//! - 世界出生点归本模块（`Admin::spawn`），不得被个人回家点或个人重生点覆盖；
//! - 个人重生点归 `mw-play::life`；
//! - 个人回家点与领地/队伍权限归 `mw-claims` / `mw-mod-claims`（未启用 `claims` 时由
//!   路标域 `mw-mod-waypoints` 的家回退存储作为纯底座回退）。

use crate::game::VoxelGame;
use glam::DVec3;
use mw_world::{BlockPos, BlockRegistry};

/// 一局的固定信息和进行中的传送。
pub(crate) struct Admin {
    pub seed: i64,
    pub spawn: DVec3,
    /// 已下达但目的地区块还没加载好的传送。
    pub pending: Option<DVec3>,
    /// 上次提示已达水平边界的游戏时间（毫秒），用于节流避免刷屏。
    pub boundary_hint_ms: Option<u64>,
}

impl Admin {
    pub fn new(seed: i64, spawn: DVec3) -> Self {
        Self {
            seed,
            spawn,
            pending: None,
            boundary_hint_ms: None,
        }
    }
}

/// 传送落点最多向上找多少格。
const LIFT_MAX: i32 = 96;
/// 水平边界提示的最短间隔（游戏时间，毫秒）。
const BOUNDARY_HINT_COOLDOWN_MS: u64 = 3_000;

impl VoxelGame {
    pub fn seed(&self) -> i64 {
        self.admin.seed
    }

    /// 这个世界钉选的生成器版本与预设名（`/seed` 显示用）。
    pub fn generator(&self) -> (u32, &str) {
        (self.generator.version, &self.generator.preset)
    }

    /// 出生点的脚底位置。
    pub fn spawn(&self) -> DVec3 {
        self.admin.spawn
    }

    /// 传送到 `feet`（脚底中心）。目的地区块没加载时玩家停在原地等它加载，
    /// 加载好后若落点卡在方块里，会往上抬到有两格空位的地方。
    /// 非有限或超出水平世界边界时拒绝执行并提示，不做静默截断。
    pub fn teleport(&mut self, feet: impl Into<DVec3>) {
        let feet = feet.into();
        if !mw_world::in_horizontal_bounds_f64(feet.x, feet.z) || !feet.y.is_finite() {
            self.admin.pending = None;
            self.push_boundary_notice(self.dim.simulation.now_ms());
            return;
        }
        self.admin.pending = Some(feet);
        self.dims.travel.search = None;
        self.player.teleport(feet);
    }

    fn push_boundary_notice(&mut self, now_ms: u64) {
        let due = self
            .admin
            .boundary_hint_ms
            .is_none_or(|last| now_ms.saturating_sub(last) >= BOUNDARY_HINT_COOLDOWN_MS);
        if due {
            self.admin.boundary_hint_ms = Some(now_ms);
            self.life.pending_notices.push(crate::i18n::tr_args(
                "play.world.boundary_reached",
                &[("limit", &mw_world::HORIZONTAL_LIMIT.to_string())],
            ));
        }
    }

    /// 把玩家水平位置限制在世界边界内，并在触边或越界时按游戏时间节流提示。
    /// 返回是否实际修改了位置（调用方据此刷新相机）。
    pub(crate) fn clamp_player_horizontal(
        &mut self,
        now_ms: u64,
        notices: &mut Vec<String>,
    ) -> bool {
        let pos = self.player.body.pos;
        let lim = f64::from(mw_world::HORIZONTAL_LIMIT_F32);
        let clamp = |v: f64| {
            let c = if v.is_finite() {
                v.clamp(-lim, lim)
            } else {
                0.0
            };
            (c, c != v)
        };
        let ((x, hit_x), (z, hit_z)) = (clamp(pos.x), clamp(pos.z));
        let edge_x = (pos.x >= lim && self.player.body.vel.x > 0.0)
            || (pos.x <= -lim && self.player.body.vel.x < 0.0);
        let edge_z = (pos.z >= lim && self.player.body.vel.z > 0.0)
            || (pos.z <= -lim && self.player.body.vel.z < 0.0);
        if hit_x || hit_z {
            let prev = self.player.previous();
            let ((px, _), (pz, _)) = (clamp(prev.x), clamp(prev.z));
            let mut vel = self.player.body.vel;
            if hit_x {
                vel.x = 0.0;
            }
            if hit_z {
                vel.z = 0.0;
            }
            self.player.carry(mw_player::Carried {
                pos: DVec3::new(x, pos.y, z),
                previous: DVec3::new(px, prev.y, pz),
                vel,
                look: self.player.look,
            });
        }
        if edge_x {
            self.player.body.vel.x = 0.0;
        }
        if edge_z {
            self.player.body.vel.z = 0.0;
        }
        if hit_x || hit_z || edge_x || edge_z {
            let due = self
                .admin
                .boundary_hint_ms
                .is_none_or(|last| now_ms.saturating_sub(last) >= BOUNDARY_HINT_COOLDOWN_MS);
            if due {
                self.admin.boundary_hint_ms = Some(now_ms);
                notices.push(crate::i18n::tr_args(
                    "play.world.boundary_reached",
                    &[("limit", &mw_world::HORIZONTAL_LIMIT.to_string())],
                ));
            }
        }
        hit_x || hit_z
    }

    /// 是否有传送正在等区块加载。
    pub fn teleporting(&self) -> bool {
        self.admin.pending.is_some()
    }

    /// 允许或禁止飞行（创造模式才允许）。禁止时立刻停止飞行。
    pub fn allow_flight(&mut self, on: bool) {
        self.player.body.can_fly = on;
        if !on {
            self.player.body.flying = false;
        }
    }

    pub fn flying(&self) -> bool {
        self.player.body.flying
    }

    /// 开关飞行。不允许飞行时返回 `false`。
    pub fn set_flying(&mut self, on: bool) -> bool {
        if on && !self.player.body.can_fly {
            return false;
        }
        self.player.body.flying = on;
        self.player.body.vel.y = 0.0;
        true
    }

    /// 自适应飞行的开关。联机生存身份要关掉，服务端按普通速度核对。
    pub fn set_cruise(&mut self, on: bool) {
        self.player.cruise.enabled = on;
    }

    /// 冲刺键是否按着。
    pub fn set_dash(&mut self, held: bool) {
        self.player.cruise.set_dash(held);
    }

    /// 指定飞行速度（方块每秒），0 是自动。
    pub fn set_fly_speed(&mut self, speed: f32) {
        let chosen = (speed > 0.0).then_some(speed);
        self.player.cruise.set_speed(chosen);
    }

    /// 现在能不能调飞行速度：允许飞行且自适应飞行开着。
    pub fn can_tune_flight(&self) -> bool {
        self.player.body.can_fly && self.player.cruise.enabled
    }

    /// 飞行中的目标速度、是否自动、被什么限速；没在飞或没启用时为 `None`。
    pub fn cruise_view(&self) -> Option<(f32, bool, Option<mw_player::CruiseLimit>)> {
        let c = &self.player.cruise;
        (self.player.body.flying && c.enabled).then(|| (c.speed(), c.chosen().is_none(), c.limit()))
    }

    /// 现在是不是旧重力手感。
    pub fn old_gravity(&self) -> bool {
        self.player.cfg.old_gravity()
    }

    /// 换重力手感（见 [`mw_player::PlayerConfig::set_old_gravity`]），返回换完是不是旧手感。
    pub fn set_old_gravity(&mut self, old: Option<bool>) -> bool {
        let old = old.unwrap_or(!self.player.cfg.old_gravity());
        self.player.cfg.set_old_gravity(old);
        old
    }

    /// 移动速度倍率，1 为默认。
    pub fn set_speed_scale(&mut self, k: f32) {
        self.player.cfg.speed_scale = k;
    }

    pub fn speed_scale(&self) -> f32 {
        self.player.cfg.speed_scale
    }

    fn blocked(&self, x: i32, y: i32, z: i32) -> bool {
        let solid = |dy| {
            self.block(BlockPos::new(x, y + dy, z))
                .and_then(|b| self.registry.def(b))
                .is_some_and(|d| d.solid)
        };
        solid(0) || solid(1)
    }

    /// 每帧开头调用：等到目的地区块加载好，再把落点抬出方块。
    pub(crate) fn settle_teleport(&mut self) {
        let Some(at) = self.admin.pending else {
            return;
        };
        // 世界以下是虚空：不能把人抬回地面，否则能否摔死取决于区块加载得快不快。
        if at.y < f64::from(crate::life::VOID_Y) {
            self.admin.pending = None;
            self.player.teleport(at);
            return;
        }
        let (Some(x), Some(z)) = (
            mw_world::floor_to_coord(at.x),
            mw_world::floor_to_coord(at.z),
        ) else {
            self.admin.pending = None;
            self.push_boundary_notice(self.dim.simulation.now_ms());
            return;
        };
        let Some(mut y) = mw_world::floor_to_coord(at.y) else {
            self.admin.pending = None;
            return;
        };
        if self.block(BlockPos::new(x, y, z)).is_none() {
            self.player.teleport(at);
            return;
        }
        let top = y + LIFT_MAX;
        while y < top {
            if self.block(BlockPos::new(x, y, z)).is_none()
                || self.block(BlockPos::new(x, y + 1, z)).is_none()
            {
                let next = DVec3::new(at.x, f64::from(y), at.z);
                self.admin.pending = Some(next);
                self.player.teleport(next);
                return;
            }
            if !self.blocked(x, y, z) {
                break;
            }
            y += 1;
        }
        self.admin.pending = None;
        self.player.teleport(DVec3::new(at.x, f64::from(y), at.z));
    }
}

impl Drop for VoxelGame {
    fn drop(&mut self) {
        if let Err(e) = self.save() {
            eprintln!("退出时存档失败：{e}");
        }
    }
}
