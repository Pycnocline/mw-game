//! 阴影图脏刷新状态机：将阴影图与 `cached_light_vp` 严格绑定，防滑移与昼夜冻结。
use glam::{Mat4, Vec3};

/// 相机滞回缓冲框半宽（格）。明显大于单个阴影纹素（`128 / 2048 = 0.0625` 格），
/// 避免步行移动时每帧触发整张阴影图重绘。
pub const HYSTERESIS_BLOCKS: f32 = 1.0;

/// 太阳方向角度变化重绘阈值（弧度，约 0.23°）。
pub const SUN_ANGLE_THRESHOLD_RAD: f32 = 0.004;

/// 判定区块变更是否落入阴影范围的半径（与阴影投射体筛选一致）。
pub const SHADOW_REACH: f32 = super::shadow::RADIUS + 14.0;

/// 阴影图缓存状态：追踪上次重绘时的锚点相机、太阳方向、矩阵与范围内脏标志。
#[derive(Clone, Debug, Default)]
pub struct ShadowCache {
    valid: bool,
    last_shadow_on: bool,
    anchor_eye: Vec3,
    last_sun_dir: Vec3,
    cached_light_vp: Mat4,
    chunks_dirty: bool,
    redraw_count: u64,
}

impl ShadowCache {
    /// 通知某区块已上传/替换/移除；仅当其中心位于阴影范围内时置脏。
    pub fn mark_chunk_changed(&mut self, key: [i32; 3]) {
        if !self.valid || !self.last_shadow_on {
            self.chunks_dirty = true;
            return;
        }
        let centre =
            Vec3::new(key[0] as f32, key[1] as f32, key[2] as f32) * 16.0 + Vec3::splat(8.0);
        if centre.distance_squared(self.anchor_eye) <= SHADOW_REACH * SHADOW_REACH {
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
        let moved_out = (eye.x - self.anchor_eye.x).abs() > HYSTERESIS_BLOCKS
            || (eye.y - self.anchor_eye.y).abs() > HYSTERESIS_BLOCKS
            || (eye.z - self.anchor_eye.z).abs() > HYSTERESIS_BLOCKS;
        let sun_moved =
            sun_norm.dot(self.last_sun_dir).clamp(-1.0, 1.0).acos() > SUN_ANGLE_THRESHOLD_RAD;
        let redraw =
            !self.valid || !self.last_shadow_on || self.chunks_dirty || moved_out || sun_moved;
        if redraw {
            let vp = build_vp(eye, sun_dir);
            self.valid = true;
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
}
