//! 阴影图脏刷新状态机：将阴影图与 `cached_light_vp` 严格绑定，防滑移与昼夜冻结。
use glam::{Mat4, Vec3};

/// 相机滞回缓冲框半宽（格）。明显大于单个阴影纹素（`128 / 2048 = 0.0625` 格），
/// 避免步行移动时每帧触发整张阴影图重绘。
pub const HYSTERESIS_BLOCKS: f32 = 1.0;

/// 太阳方向角度变化重绘阈值（弧度，约 0.23°）。
pub const SUN_ANGLE_THRESHOLD_RAD: f32 = 0.004;

/// 多久重画一次：近处紧跟相机和方块变化，远处少画几次。
#[derive(Clone, Copy, Debug)]
struct Rules {
    /// 相机滞回缓冲框半宽（格）。
    hysteresis: f32,
    /// 太阳转过多少弧度重画。
    sun_angle: f32,
    /// 判定区块变更是否落入阴影范围的半径（与阴影投射体筛选一致）。
    reach: f32,
    /// 只因区块变更而重画时，与上次至少隔多少帧。边走边载入区块时不至于每帧重画。
    rest: u32,
    /// 这个半径以内的变更另一层阴影图已经照到，这里可以晚很多帧再补。
    inner: f32,
    /// 只有内圈变更时，与上次重画至少隔多少帧。
    inner_rest: u32,
    /// 另一层本帧要重画时，这一层最多让几帧。
    patience: u32,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            hysteresis: HYSTERESIS_BLOCKS,
            sun_angle: SUN_ANGLE_THRESHOLD_RAD,
            reach: super::shadow::RADIUS + 14.0,
            rest: 0,
            inner: 0.,
            inner_rest: 0,
            patience: 0,
        }
    }
}

/// 阴影图缓存状态：追踪上次重绘时的锚点相机、太阳方向、矩阵与范围内脏标志。
#[derive(Clone, Debug, Default)]
pub struct ShadowCache {
    rules: Rules,
    /// 距上次重画多少帧。
    age: u32,
    valid: bool,
    last_shadow_on: bool,
    anchor_eye: Vec3,
    last_sun_dir: Vec3,
    cached_light_vp: Mat4,
    chunks_dirty: bool,
    inner_dirty: bool,
    /// 已经让了几帧。
    waited: u32,
    redraw_count: u64,
}

impl ShadowCache {
    /// 近处阴影图的规则。
    pub fn near() -> Self {
        Self::default()
    }

    /// 远处阴影图的规则：纹素大三倍，走出几格、太阳多转一点都看不出来。
    pub fn far() -> Self {
        Self {
            rules: Rules {
                hysteresis: 8.0,
                sun_angle: 2.0 * SUN_ANGLE_THRESHOLD_RAD,
                reach: super::shadow::FAR.1 + 14.0,
                rest: 20,
                inner: super::shadow::RADIUS * 0.5,
                inner_rest: 300,
                patience: 3,
            },
            ..Self::default()
        }
    }

    /// 换了阴影图或着色器包：下一帧必须重画。
    pub fn reset(&mut self) {
        self.valid = false;
    }

    /// 通知某区块已上传/替换/移除；仅当其中心位于阴影范围内时置脏。
    pub fn mark_chunk_changed(&mut self, key: [i32; 3]) {
        if !self.valid || !self.last_shadow_on {
            self.chunks_dirty = true;
            return;
        }
        let centre =
            Vec3::new(key[0] as f32, key[1] as f32, key[2] as f32) * 16.0 + Vec3::splat(8.0);
        let away = centre.distance_squared(self.anchor_eye);
        if away <= self.rules.inner * self.rules.inner {
            self.inner_dirty = true;
        } else if away <= self.rules.reach * self.rules.reach {
            self.chunks_dirty = true;
        }
    }

    /// 标记全部阴影缓存失效（例如 `clear()`）。
    pub fn mark_all_dirty(&mut self) {
        self.chunks_dirty = true;
    }

    /// 评估本帧是否需要重绘阴影图，并返回应写入 `Globals.light_vp` 的匹配矩阵。
    ///
    /// 返回 `(needs_redraw, light_vp_for_globals)`；未触发重绘时始终复用
    /// `cached_light_vp`，保证主通道采样矩阵与阴影图内容严格一致。
    ///
    /// `busy`：另一层本帧要重画。这一层有旧图可用时让几帧，两张不挤在同一帧。
    pub fn update(
        &mut self,
        shadow_on: bool,
        busy: bool,
        eye: Vec3,
        sun_dir: Vec3,
        build_vp: impl FnOnce(Vec3, Vec3) -> Mat4,
    ) -> (bool, Mat4) {
        if !shadow_on {
            self.last_shadow_on = false;
            self.valid = false;
            self.chunks_dirty = false;
            self.inner_dirty = false;
            self.cached_light_vp = Mat4::IDENTITY;
            return (false, Mat4::IDENTITY);
        }
        let sun_norm = sun_dir.try_normalize().unwrap_or(sun_dir);
        self.age = self.age.saturating_add(1);
        let moved_out = (eye - self.anchor_eye).abs().max_element() > self.rules.hysteresis;
        let chunks_dirty = self.chunks_dirty && self.age > self.rules.rest
            || self.inner_dirty && self.age > self.rules.inner_rest;
        let sun_moved =
            sun_norm.dot(self.last_sun_dir).clamp(-1.0, 1.0).acos() > self.rules.sun_angle;
        let redraw = !self.valid || !self.last_shadow_on || chunks_dirty || moved_out || sun_moved;
        let usable = self.valid && self.last_shadow_on;
        if redraw && busy && usable && self.waited < self.rules.patience {
            self.waited += 1;
            return (false, self.cached_light_vp);
        }
        if redraw {
            self.waited = 0;
            self.inner_dirty = false;
            let vp = build_vp(eye, sun_dir);
            self.valid = true;
            self.age = 0;
            self.last_shadow_on = true;
            self.anchor_eye = eye;
            self.last_sun_dir = sun_norm;
            self.cached_light_vp = vp;
            self.chunks_dirty = false;
            self.redraw_count = self.redraw_count.saturating_add(1);
            (true, vp)
        } else {
            (false, self.cached_light_vp)
        }
    }

    /// 阴影图画的时候太阳在哪个方向。
    pub fn sun(&self) -> Vec3 {
        self.last_sun_dir
    }

    /// 阴影图画的时候以哪里为中心。
    pub fn anchor(&self) -> Vec3 {
        self.anchor_eye
    }

    /// 累计触发阴影图重绘的次数。
    pub fn redraws(&self) -> u64 {
        self.redraw_count
    }

    /// 获取当前阴影图绑定的光空间矩阵。
    #[cfg(test)]
    pub fn cached_light_vp(&self) -> Mat4 {
        self.cached_light_vp
    }
}
