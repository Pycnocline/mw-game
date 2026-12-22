//! 离多远用多粗的网格，多远就不画。静止的轮廓和会转的部分用同一套，换档和消失才会一起发生。

/// 粗网格把几格并成一格；1 是不合并。
pub const STEPS: [i32; 3] = [1, 2, 4];
/// 从多远起用 [`STEPS`] 里的第二、第三档，格。常见画面上合并后的一格约 3 到 5 个像素。
const FROM: [f32; 2] = [320., 800.];
/// 换回更细一档前要多走近这么多，免得在分界处来回换。
const HOLD: f32 = 0.9;
/// 直径小于距离的这么多分之一就不画：常见画面上不到一个半像素。
const SMALLEST: f32 = 700.;

/// 离最近处 `distance` 格时用 [`STEPS`] 里的第几档。`now` 是正在用的那一档。
#[must_use]
pub fn level(distance: f32, now: usize) -> usize {
    let at = |scale: f32| {
        FROM.iter()
            .filter(|&&from| distance >= from * scale)
            .count()
    };
    now.clamp(at(1.), at(HOLD))
}

/// 看不看得见：最近处还没完全融进雾里（雾在 `sight` 格处满），整个也没有小到看不出来。
#[must_use]
pub fn seen(distance: f32, size: f32, sight: f32) -> bool {
    distance < sight && distance < size * SMALLEST
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_get_coarser_and_do_not_flicker_at_the_edge() {
        assert_eq!(
            [0., 319., 320., 799., 800., 5000.].map(|d| level(d, 0)),
            [0, 0, 1, 1, 2, 2]
        );
        assert_eq!(level(300., 1), 1);
        assert_eq!(level(280., 1), 0);
        assert_eq!(level(750., 2), 2);
        assert_eq!(level(100., 2), 0);
    }

    #[test]
    fn small_or_foggy_things_are_not_drawn() {
        assert!(seen(1900., 200., 1945.));
        assert!(!seen(1950., 200., 1945.));
        assert!(!seen(1500., 2., 1945.));
    }
}
