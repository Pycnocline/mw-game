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
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            hysteresis: HYSTERESIS_BLOCKS,
            sun_angle: SUN_ANGLE_THRESHOLD_RAD,
            reach: super::shadow::RADIUS + 14.0,
            rest: 0,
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
        if centre.distance_squared(self.anchor_eye) <= self.rules.reach * self.rules.reach {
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
    pub fn update(
        &mut self,
        shadow_on: bool,
        eye: Vec3,
        sun_dir: Vec3,
        build_vp: impl FnOnce(Vec3, Vec3) -> Mat4,
    ) -> (bool, Mat4) {
        if !shadow_on {
            self.last_shadow_on = false;
            self.valid = false;
            self.chunks_dirty = false;
            self.cached_light_vp = Mat4::IDENTITY;
            return (false, Mat4::IDENTITY);
        }
        let sun_norm = sun_dir.try_normalize().unwrap_or(sun_dir);
        self.age = self.age.saturating_add(1);
        let moved_out = (eye - self.anchor_eye).abs().max_element() > self.rules.hysteresis;
        let chunks_dirty = self.chunks_dirty && self.age > self.rules.rest;
        let sun_moved =
            sun_norm.dot(self.last_sun_dir).clamp(-1.0, 1.0).acos() > self.rules.sun_angle;
        let redraw = !self.valid || !self.last_shadow_on || chunks_dirty || moved_out || sun_moved;
        if redraw {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_vp(eye: Vec3, sun: Vec3) -> Mat4 {
        Mat4::from_translation(eye) * Mat4::from_scale(Vec3::new(sun.x + 2.0, sun.y + 2.0, 1.0))
    }

    #[test]
    fn inside_hysteresis_and_outside_range_changes_do_not_redraw() {
        let mut cache = ShadowCache::default();
        let eye0 = Vec3::new(8.0, 64.0, 8.0);
        let sun = Vec3::new(0.3, 0.9, 0.2).normalize();
        let (dirty0, vp0) = cache.update(true, eye0, sun, fake_vp);
        assert!(dirty0);
        assert_eq!(vp0, cache.cached_light_vp());

        // 滞回框内小幅移动（大于 0.0625 纹素但小于 1.0 格）不触发重绘。
        let eye_small = eye0 + Vec3::new(0.07, 0.0, 0.5);
        let (dirty1, vp1) = cache.update(true, eye_small, sun, fake_vp);
        assert!(!dirty1);
        assert_eq!(vp1, vp0, "Globals 矩阵必须继续匹配现有阴影图");

        // 范围外区块变更不触发重绘。
        cache.mark_chunk_changed([20, 4, 20]);
        let (dirty2, vp2) = cache.update(true, eye_small, sun, fake_vp);
        assert!(!dirty2);
        assert_eq!(vp2, vp0);

        // 太阳角度变化低于阈值不触发重绘。
        let tiny_sun = (sun + Vec3::new(0.001, 0.0, 0.0)).normalize();
        let (dirty3, vp3) = cache.update(true, eye_small, tiny_sun, fake_vp);
        assert!(!dirty3);
        assert_eq!(vp3, vp0);
    }

    #[test]
    fn crossing_box_sun_angle_in_range_change_and_toggle_trigger_redraw() {
        let mut cache = ShadowCache::default();
        let eye0 = Vec3::new(8.0, 64.0, 8.0);
        let sun0 = Vec3::new(0.2, 0.95, 0.1).normalize();
        let (d0, vp0) = cache.update(true, eye0, sun0, fake_vp);
        assert!(d0);

        // 跨出滞回框立即重绘并更新矩阵。
        let eye1 = eye0 + Vec3::new(HYSTERESIS_BLOCKS + 0.1, 0.0, 0.0);
        let (d1, vp1) = cache.update(true, eye1, sun0, fake_vp);
        assert!(d1);
        assert_ne!(vp1, vp0);
        assert_eq!(vp1, cache.cached_light_vp());

        // 太阳角度超阈值立即重绘并更新矩阵。
        let sun1 = Vec3::new(0.45, 0.85, 0.1).normalize();
        let (d2, vp2) = cache.update(true, eye1, sun1, fake_vp);
        assert!(d2);
        assert_ne!(vp2, vp1);
        assert_eq!(vp2, cache.cached_light_vp());

        // 范围内区块变更立即重绘。
        cache.mark_chunk_changed([1, 4, 0]);
        let (d3, vp3) = cache.update(true, eye1, sun1, fake_vp);
        assert!(d3);
        assert_eq!(vp3, cache.cached_light_vp());

        // shadow_on 切换：关闭返回单位阵，再开启立即重绘并更新矩阵。
        let (d_off, vp_off) = cache.update(false, eye1, sun1, fake_vp);
        assert!(!d_off);
        assert_eq!(vp_off, Mat4::IDENTITY);
        let eye2 = eye1 + Vec3::new(0.1, 0.0, 0.0);
        let (d_on, vp_on) = cache.update(true, eye2, sun1, fake_vp);
        assert!(d_on);
        assert_eq!(vp_on, fake_vp(eye2, sun1));
        assert_eq!(vp_on, cache.cached_light_vp());
        assert_eq!(cache.redraws(), 5);
    }

    #[test]
    fn the_far_map_waits_between_chunk_changes_but_never_drops_one() {
        let mut cache = ShadowCache::far();
        let (eye, sun) = (Vec3::new(8.0, 64.0, 8.0), Vec3::new(0.2, 0.95, 0.1));
        assert!(cache.update(true, eye, sun, fake_vp).0);
        // 每帧都有新区块：隔够帧数才重画一次。
        let mut frames = Vec::new();
        for frame in 1..=60 {
            cache.mark_chunk_changed([10, 4, 0]);
            if cache.update(true, eye, sun, fake_vp).0 {
                frames.push(frame);
            }
        }
        assert_eq!(frames, [21, 42]);
        // 最后一次变更不会漏掉。
        assert!((0..21).any(|_| cache.update(true, eye, sun, fake_vp).0));
        assert!(!(0..40).any(|_| cache.update(true, eye, sun, fake_vp).0));
        // 走几步不重画，走远了立刻重画。
        assert!(!cache.update(true, eye + Vec3::X * 7.0, sun, fake_vp).0);
        assert!(cache.update(true, eye + Vec3::X * 9.0, sun, fake_vp).0);
        cache.reset();
        assert!(cache.update(true, eye + Vec3::X * 9.0, sun, fake_vp).0);
    }
}
