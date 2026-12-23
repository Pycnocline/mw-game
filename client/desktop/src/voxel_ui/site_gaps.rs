//! 厂房缺口的两个按钮：转头去看最近的缺口，开关世界里的描边。只动本机画面，单机联机都不发命令。

use super::VoxelUi;
use glam::Vec3;
use mw_play::{SiteAction, SitePage, VoxelGame};
use mw_ui::i18n::{tr, tr_args};
use mw_world::BlockPos;

/// 去看最近的缺口。
const LOOK: &str = "gap_look";
/// 收起描边。
const HIDE: &str = "gap_hide";
/// 重新描边。
const SHOW: &str = "gap_show";
/// 眼睛离脚多高。
const EYE: f64 = 1.62;

/// 页面列出的缺口坐标。
pub(super) fn gaps(page: &SitePage) -> Vec<BlockPos> {
    let rows = page.rows.iter();
    rows.filter_map(|(k, v)| mw_play::gap_cell(k, v)).collect()
}

/// 有缺口的页面多给的按钮；`hidden` 是描边此刻收着。
pub(super) fn buttons(gaps: &[BlockPos], hidden: bool) -> Vec<SiteAction> {
    let keys = [LOOK, if hidden { SHOW } else { HIDE }];
    let keys = keys.into_iter().filter(|_| !gaps.is_empty());
    keys.map(|key| SiteAction {
        key: key.into(),
        target: "".into(),
        op: "".into(),
        args: "".into(),
    })
    .collect()
}

/// 按钮文字；不是这里的按钮为 `None`。
pub(super) fn label(key: &str) -> Option<String> {
    [LOOK, HIDE, SHOW]
        .contains(&key)
        .then(|| tr(&format!("ui.site.act.{key}")))
}

/// 离 `eye` 最近的缺口，连同偏航、俯仰（弧度）和距离（格，取整）。
fn nearest(gaps: &[BlockPos], eye: glam::DVec3) -> Option<(BlockPos, [f32; 2], u32)> {
    let way = |p: &BlockPos| {
        let middle = glam::DVec3::new(p.x.into(), p.y.into(), p.z.into()) + 0.5;
        (middle - eye).as_vec3()
    };
    let near = |a: &&BlockPos, b: &&BlockPos| way(a).length().total_cmp(&way(b).length());
    let p = gaps.iter().min_by(near)?;
    let (d, far) = (way(p).normalize_or(Vec3::NEG_Z), way(p).length());
    Some((*p, [d.x.atan2(-d.z), d.y.asin()], far.round() as u32))
}

impl VoxelUi {
    /// 按了缺口按钮。不是这类按钮返回 `None`，否则返回给玩家看的提示（没有提示为空）。
    pub(super) fn press_gaps(&mut self, game: &mut VoxelGame, key: &str) -> Option<Option<String>> {
        let site = self.site_at.as_mut()?;
        match key {
            HIDE | SHOW => {
                site.hidden = key == HIDE;
                self.ui.ui.close();
                Some(None)
            }
            LOOK => {
                site.hidden = false;
                let eye = game.player().body.pos + glam::DVec3::Y * EYE;
                let (p, [yaw, pitch], far) = nearest(&site.gaps, eye)?;
                let look = &mut game.player_mut().look;
                (look.yaw, look.pitch) = (yaw, pitch);
                self.ui.ui.close();
                let at = format!("{} {} {}", p.x, p.y, p.z);
                let words = [("at", at.as_str()), ("n", &far.to_string())];
                Some(Some(tr_args("ui.site.gap_seen", &words)))
            }
            _ => None,
        }
    }

    /// 要在世界里描边的厂房缺口；玩家收起描边时为空。
    pub(crate) fn site_gaps(&self) -> &[BlockPos] {
        let site = self.site_at.as_ref().filter(|s| !s.hidden);
        site.map_or(&[], |s| &s.gaps)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_gap_is_faced_squarely() {
        let gaps = [BlockPos::new(30, 5, 0), BlockPos::new(0, 5, 9)];
        let eye = glam::DVec3::new(0.5, 5.5, 0.5);
        let (p, [yaw, pitch], far) = nearest(&gaps, eye).unwrap();
        assert_eq!((p, far), (gaps[1], 9));
        // 正南，平视。
        assert!((yaw.abs() - std::f32::consts::PI).abs() < 1e-5 && pitch.abs() < 1e-5);
        let up = [BlockPos::new(0, 15, 0)];
        assert!((nearest(&up, eye).unwrap().1[1] - std::f32::consts::FRAC_PI_2).abs() < 1e-3);
        assert!(nearest(&[], eye).is_none());
    }

    #[test]
    fn buttons_come_only_with_gaps_and_the_second_one_toggles() {
        let gaps = [BlockPos::new(0, 0, 0)];
        let keys = |hidden| {
            buttons(&gaps, hidden)
                .into_iter()
                .map(|a| a.key.to_string())
        };
        assert_eq!(keys(false).collect::<Vec<_>>(), [LOOK, HIDE]);
        assert_eq!(keys(true).collect::<Vec<_>>(), [LOOK, SHOW]);
        assert!(buttons(&[], false).is_empty());
    }
}
