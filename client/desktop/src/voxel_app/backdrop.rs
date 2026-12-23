//! 退出世界返回主界面时的背景视角计算与局内视觉残留清理。
//!
//! 保留“退出后继续以刚才的世界作为主界面背景”的体验，同时保证镜头对齐格子中心、
//! 周围 3×3 列及近裁剪面 360° 环视不穿入实心方块、液体、结构或附着空间。

use glam::Vec3;
use mw_graphics::Renderer;
use mw_play::VoxelGame;
use mw_player::ViewMode;
use mw_scene::voxel::rain::RainCover;
use mw_world::{BlockPos, BlockRegistry};

/// 标题界面纯天空默认镜头高度与仰角。
pub(super) const DEFAULT_EYE: Vec3 = Vec3::new(0., 12., 0.);
pub(super) const DEFAULT_PITCH: f32 = 0.08;
/// 有已加载世界或附着空间时使用的微俯角，便于看清地形与建筑。
const WORLD_PITCH: f32 = -0.18;
/// 标题背景缓慢水平环视的角速度（弧度/秒）。
pub(super) const TURN_SPEED: f32 = 0.05;
/// 相对 3×3 列最高阻挡方块顶面的舒适抬升高度与最小保证净空（格）。
const SURFACE_CLEARANCE_Y: f32 = 6.0;
const MIN_CLEARANCE_Y: f32 = 2.5;
/// 遇到附着空间（大环/载具）等遮挡时逐格抬升的最大步数。
const MAX_LIFT_STEPS: i32 = 128;

/// 退出世界后留在标题主界面的安全背景视角。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct TitleBackdrop {
    pub eye: Vec3,
    pub yaw: f32,
    pub pitch: f32,
}

impl TitleBackdrop {
    /// 返回第 `seconds` 秒时缓慢水平环视的朝向向量。
    pub(super) fn forward_at(self, seconds: f32) -> Vec3 {
        let yaw = self.yaw + seconds * TURN_SPEED;
        let cos_p = self.pitch.cos();
        Vec3::new(yaw.sin() * cos_p, self.pitch.sin(), yaw.cos() * cos_p)
    }
}

/// 标题背景选点所需的只读世界查询接口。
pub(super) trait BackdropQuery {
    /// 世界整格是否包含阻挡视角的非空气方块（实心、液体、流体或可见结构）。
    fn cell_blocked(&self, x: i32, y: i32, z: i32) -> bool;
    /// 世界坐标周围 3×3×3 局部格内是否被附着空间（大环/载具/转子）占用。
    fn space_blocked(&self, pos: Vec3) -> bool;
    /// 返回 `(cx, cz)` 周围 3×3 列已加载区块覆盖的 Y 闭区间；全未加载时为 `None`。
    fn loaded_y_range(&self, cx: i32, cz: i32) -> Option<(i32, i32)>;
}

struct GameBackdrop<'a>(&'a VoxelGame);

impl BackdropQuery for GameBackdrop<'_> {
    fn cell_blocked(&self, x: i32, y: i32, z: i32) -> bool {
        let Some(id) = self.0.block(BlockPos::new(x, y, z)) else {
            return false;
        };
        if id == mw_world::AIR {
            return false;
        }
        self.0
            .registry()
            .def(id)
            .is_some_and(|d| d.solid || d.liquid || d.fluid.is_some() || d.visible)
    }

    fn space_blocked(&self, pos: Vec3) -> bool {
        self.0.space_blocks_near(pos)
    }

    fn loaded_y_range(&self, cx: i32, cz: i32) -> Option<(i32, i32)> {
        let (c_min_x, c_max_x) = ((cx - 1) >> 4, (cx + 1) >> 4);
        let (c_min_z, c_max_z) = ((cz - 1) >> 4, (cz + 1) >> 4);
        let (mut min_c, mut max_c) = (None::<i32>, None::<i32>);
        for c in self.0.loaded_chunks() {
            if (c_min_x..=c_max_x).contains(&c.x) && (c_min_z..=c_max_z).contains(&c.z) {
                min_c = Some(min_c.map_or(c.y, |m| m.min(c.y)));
                max_c = Some(max_c.map_or(c.y, |m| m.max(c.y)));
            }
        }
        Some((min_c? << 4, (max_c? << 4) + 15))
    }
}

/// 在 `(cx, cz)` 周围 3×3 列中自顶向下查找最高的阻挡方块 Y 下标。
fn highest_blocked_in_3x3(query: &impl BackdropQuery, cx: i32, cz: i32) -> Option<i32> {
    let (min_y, max_y) = query.loaded_y_range(cx, cz)?;
    for y in (min_y..=max_y).rev() {
        for dz in -1..=1 {
            for dx in -1..=1 {
                if query.cell_blocked(cx + dx, y, cz + dz) {
                    return Some(y);
                }
            }
        }
    }
    None
}

/// 检查 `(cx, cy, cz)` 周围 3×3×3 世界整格是否全部为空。
fn world_neighborhood_blocked(query: &impl BackdropQuery, cx: i32, cy: i32, cz: i32) -> bool {
    for dy in -1..=1 {
        for dz in -1..=1 {
            for dx in -1..=1 {
                if query.cell_blocked(cx + dx, cy + dy, cz + dz) {
                    return true;
                }
            }
        }
    }
    false
}

/// 根据玩家/镜头当前位置与世界状态计算安全的标题背景视角。
pub(super) fn choose_backdrop(eye: Vec3, yaw: f32, query: &impl BackdropQuery) -> TitleBackdrop {
    let safe_yaw = if yaw.is_finite() { yaw } else { 0. };
    if !eye.is_finite() {
        return TitleBackdrop {
            eye: DEFAULT_EYE,
            yaw: safe_yaw,
            pitch: DEFAULT_PITCH.asin(),
        };
    }
    let cx = eye.x.floor() as i32;
    let cz = eye.z.floor() as i32;
    let x = cx as f32 + 0.5;
    let z = cz as f32 + 0.5;

    let world_top = highest_blocked_in_3x3(query, cx, cz);
    let min_world_y = world_top.map_or(eye.y, |top| (top + 1) as f32 + MIN_CLEARANCE_Y);
    let preferred_y = world_top.map_or(eye.y, |top| (top + 1) as f32 + SURFACE_CLEARANCE_Y);
    let mut y = eye.y.max(preferred_y).max(min_world_y);

    let mut lifted_by_space = false;
    for _ in 0..MAX_LIFT_STEPS {
        let cy = y.floor() as i32;
        let world_hit = world_neighborhood_blocked(query, cx, cy, cz);
        let space_hit = query.space_blocked(Vec3::new(x, y, z))
            || query.space_blocked(Vec3::new(x, y - 0.25, z));
        if !world_hit && !space_hit {
            break;
        }
        lifted_by_space |= space_hit;
        y += 1.0;
    }
    if lifted_by_space {
        // 越过附着空间顶面后再留出一格净空，避免微俯角环视时近裁剪面贴近顶面。
        let extra = y + 1.0;
        let cy = extra.floor() as i32;
        if !world_neighborhood_blocked(query, cx, cy, cz)
            && !query.space_blocked(Vec3::new(x, extra, z))
            && !query.space_blocked(Vec3::new(x, extra - 0.25, z))
        {
            y = extra;
        }
    }

    let pitch = if world_top.is_some() || lifted_by_space {
        WORLD_PITCH
    } else {
        DEFAULT_PITCH.asin()
    };
    TitleBackdrop {
        eye: Vec3::new(x, y, z),
        yaw: safe_yaw,
        pitch,
    }
}

/// 在销毁 `VoxelGame` 之前，依据当前视角与世界计算安全的标题背景视角。
pub(super) fn backdrop_for_game(
    game: &VoxelGame,
    view_mode: ViewMode,
    command_camera: Option<(Vec3, Vec3)>,
) -> TitleBackdrop {
    let (eye, forward) = if let Some((eye, forward)) = command_camera {
        (eye, forward)
    } else if let Some((eye, _)) = game.space_camera() {
        let (forward, _) = game
            .space_view()
            .unwrap_or_else(|| (game.player().look.direction(), Vec3::Y));
        let (e, f) = game.render_view(view_mode, glam::DVec3::from_array(eye), forward);
        (e.as_vec3(), f)
    } else {
        let eye = game.player().camera().eye;
        let forward = game.player().look.direction();
        let (e, f) = game.render_view(view_mode, eye, forward);
        (e.as_vec3(), f)
    };
    let yaw =
        if forward.x.is_finite() && forward.z.is_finite() && (forward.x != 0. || forward.z != 0.) {
            forward.x.atan2(forward.z)
        } else {
            0.
        };
    choose_backdrop(eye, yaw, &GameBackdrop(game))
}

/// 清空第一人称手及全部局内视觉残留，同时保留已加载的区块网格作为背景世界。
pub(super) fn clear_world_residuals(gpu: &mut Renderer) {
    gpu.set_hand(None);
    gpu.set_peek(None);
    if let Some((voxels, device)) = gpu.voxels() {
        // 别的玩家、生物和掉落物不留在背景里。
        voxels.set_dynamic(device, &[]);
        voxels.set_unseen(device, &[]);
        voxels.set_crack(None);
        voxels.set_submerged(None);
        voxels.hand_lamp = [0.; 4];
        voxels.set_rain(0., &RainCover::default(), 0.);
        voxels.sky_override = None;
        voxels.set_energy(&[]);
        voxels.clear_plumes();
        voxels.clear_particles();
    }
}

impl super::Play {
    /// 回标题：留下窗口和显卡，拍一张背景，世界的东西都放掉。
    pub(super) fn into_shell(mut self) -> super::Shell {
        let backdrop = backdrop_for_game(&self.game, self.overlay.view, self.command.camera());
        clear_world_residuals(&mut self.gpu);
        // 插帧测试不带出这个世界。
        self.overlay.gen_test.stop();
        self.apply_quality();
        crate::global_light::forget_flip();
        self.invalidate_snapshot();
        super::Shell {
            window: self.window,
            gui: self.gui,
            gpu: self.gpu,
            pacer: self.pacer,
            sfx: self.overlay.sfx,
            backdrop: Some(backdrop),
        }
    }
}

#[cfg(test)]
mod tests;
