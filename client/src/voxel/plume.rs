//! 冷却塔白汽的画面数据和浓淡过渡。纯数据，图形后端照着画。

/// 一处白汽。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plume {
    /// 汽口中心，世界坐标。
    pub mouth: [f32; 3],
    /// 汽口半径，格。
    pub radius: f32,
    /// 浓淡，0..=1。
    pub strength: f32,
}

/// 从没有到最浓要几秒。
const FADE_SECONDS: f32 = 8.;

/// 让浓淡慢慢变：开机时渐渐冒起来，停机后渐渐散掉。
#[derive(Clone, Debug, Default)]
pub struct PlumeFade {
    now: Vec<Plume>,
}

impl PlumeFade {
    /// 朝 `goal` 走 `dt` 秒。头一次见到的汽口直接用它的浓淡：那是刚载入，不是刚开机；
    /// 不再列出的汽口直接去掉。
    pub fn step(&mut self, goal: &[Plume], dt: f32) {
        let most = dt.max(0.) / FADE_SECONDS;
        let was = std::mem::take(&mut self.now);
        self.now = goal
            .iter()
            .map(|g| {
                let old = was.iter().find(|p| p.mouth == g.mouth);
                let from = old.map_or(g.strength, |p| p.strength);
                Plume {
                    strength: from + (g.strength - from).clamp(-most, most),
                    ..*g
                }
            })
            .collect();
    }

    /// 现在该画的，已经散尽的不列。
    pub fn shown(&self) -> impl Iterator<Item = &Plume> {
        self.now.iter().filter(|p| p.strength > 0.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plume(strength: f32) -> Plume {
        Plume {
            mouth: [1., 2., 3.],
            radius: 13.,
            strength,
        }
    }

    #[test]
    fn a_plume_thins_out_over_seconds_but_loads_at_once() {
        let mut fade = PlumeFade::default();
        let shown = |f: &PlumeFade| f.shown().map(|p| p.strength).collect::<Vec<_>>();
        fade.step(&[plume(1.)], 0.);
        assert_eq!(shown(&fade), [1.]);
        fade.step(&[plume(0.)], 2.);
        assert_eq!(shown(&fade), [0.75]);
        fade.step(&[plume(0.)], 60.);
        assert!(shown(&fade).is_empty());
        fade.step(&[plume(1.)], 4.);
        assert_eq!(shown(&fade), [0.5]);
        fade.step(&[], 0.1);
        assert!(shown(&fade).is_empty());
    }
}
