//! 哪几盏灯占着灯影图：取离相机最近的，灯和周围区块都没变就不重画。
use super::super::chunk_table::ChunkTable;
use super::super::select;
use super::LAMPS;
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use mw_scene::voxel::lamps::Lamp;

/// 这么多格以外的灯不投影子。
const REACH: f32 = 48.;
/// 离名额边缘不到这么多格的灯逐渐淡掉，进出名额时看不出跳变。
const FADE: f32 = 6.;
/// 背对着相机的灯当作远这么多格。
const BEHIND: f32 = 12.;
/// 一帧最多重画几盏，其余下一帧再画。
const PER_FRAME: usize = 2;
/// 没有指定颜色的灯：近处偏黄的火光，与着色器的 `lamp_light` 相同。
const FIRE: Vec3 = Vec3::new(0.72, 0.38, 0.155);
/// 按余弦受光后平均变暗，补回来。
const FACING_GAIN: f32 = 1.4;

/// 着色器读的一盏灯。
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Entry {
    pub at: [f32; 4],
    pub color: [f32; 4],
}

/// 占着一套图的灯。
#[derive(Clone, Copy)]
pub struct Held {
    pub lamp: Lamp,
    fade: f32,
    /// 画图时周围区块的样子；还没画过时为 `None`。
    pub drawn: Option<u64>,
}

/// 各套图现在归谁。
#[derive(Default)]
pub struct Roster(pub [Option<Held>; LAMPS]);

impl Roster {
    /// 让离 `eye` 最近的灯占着图，返回这一帧要重画的位置，近的在前。
    pub fn choose(&mut self, table: &ChunkTable, eye: Vec3) -> Vec<(usize, u64)> {
        let mut near: Vec<(f32, Lamp)> = (0..table.len() as u32)
            .filter(|&slot| !table.chunk(slot).lamps.is_empty())
            .filter(|&slot| select::distance_sq(table, slot, eye) < (REACH + 14.).powi(2))
            .flat_map(|slot| &table.chunk(slot).lamps)
            .map(|lamp| (rank(lamp, eye), *lamp))
            .filter(|(away, _)| *away < REACH)
            .collect();
        near.sort_by(|a, b| {
            let place = |l: &Lamp| l.at.map(f32::to_bits);
            (a.0.total_cmp(&b.0)).then_with(|| place(&a.1).cmp(&place(&b.1)))
        });
        let cut = near.get(LAMPS).map_or(REACH, |(away, _)| *away);
        near.truncate(LAMPS);
        for held in &mut self.0 {
            *held = held.filter(|h| near.iter().any(|(_, lamp)| *lamp == h.lamp));
        }
        let mut stale = Vec::new();
        for (away, lamp) in near {
            let same = |h: &Option<Held>| h.is_some_and(|h| h.lamp == lamp);
            let Some(slot) =
                (self.0.iter().position(same)).or_else(|| self.0.iter().position(Option::is_none))
            else {
                continue;
            };
            let held = self.0[slot].get_or_insert(Held {
                lamp,
                fade: 0.,
                drawn: None,
            });
            held.fade = ((cut - away) / FADE).clamp(0., 1.);
            let now = surroundings(table, &lamp);
            if held.drawn != Some(now) {
                stale.push((slot, now));
            }
        }
        // 刚进世界时一张都没有，一次画齐。
        if self.0.iter().flatten().any(|h| h.drawn.is_some()) {
            stale.truncate(PER_FRAME);
        }
        stale
    }

    pub fn entries(&self) -> [Entry; LAMPS] {
        self.0.map(|held| match held {
            Some(h) if h.drawn.is_some() => Entry {
                at: Vec3::from(h.lamp.at).extend(f32::from(h.lamp.level)).into(),
                color: tint(&h.lamp).extend(h.fade).into(),
            },
            _ => Entry::zeroed(),
        })
    }
}

/// 灯离相机多远。嵌在地里、墙里又背对着相机的灯，照亮的地方多半看不见，排到后面。
fn rank(lamp: &Lamp, eye: Vec3) -> f32 {
    let to = eye - Vec3::from(lamp.at);
    let away = to.dot(Vec3::from(lamp.side.map(f32::from))) < 0.;
    to.length() + if away { BEHIND } else { 0. }
}

/// 灯照得到的那些区块现在的样子，任何一个换了网格都会变。
fn surroundings(table: &ChunkTable, lamp: &Lamp) -> u64 {
    let reach = f32::from(lamp.level) + 1.;
    let [x, y, z] = lamp.at.map(|v| {
        let side = |v: f32| (v / 16.).floor() as i32;
        side(v - reach)..=side(v + reach)
    });
    let mut mark = 0xcbf2_9ce4_8422_2325u64;
    for key in x.flat_map(|x| {
        let z = z.clone();
        y.clone()
            .flat_map(move |y| z.clone().map(move |z| [x, y, z]))
    }) {
        let revision = table.get(&key).map_or(u64::MAX, |c| c.revision);
        mark = (mark ^ revision).wrapping_mul(0x0000_0100_0000_01b3);
    }
    mark
}

/// 灯的线性颜色。指定了颜色的灯和火光一样亮，只是颜色不同。
fn tint(lamp: &Lamp) -> Vec3 {
    let luma = Vec3::new(0.2126, 0.7152, 0.0722);
    let strength = f32::from(lamp.level) / 14.;
    let color = if lamp.color == [255; 3] {
        FIRE
    } else {
        let c = Vec3::from(lamp.color.map(|v| (f32::from(v) / 255.).powf(2.2)));
        c * (FIRE.dot(luma) / c.dot(luma).max(0.05))
    };
    color * strength * strength * FACING_GAIN
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lamps_facing_away_wait_behind_the_others() {
        let lamp = |side| Lamp {
            at: [0.; 3],
            color: [255; 3],
            level: 14,
            side,
        };
        let eye = Vec3::new(0., 3., 0.);
        assert_eq!(rank(&lamp([0; 3]), eye), 3.);
        assert_eq!(rank(&lamp([0, 1, 0]), eye), 3.);
        assert_eq!(rank(&lamp([0, -1, 0]), eye), 3. + BEHIND);
    }

    #[test]
    fn coloured_lamps_are_as_bright_as_fire() {
        let lamp = |color| Lamp {
            at: [0.; 3],
            color,
            level: 14,
            side: [0; 3],
        };
        let luma = |c: Vec3| c.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        let (fire, green) = (tint(&lamp([255; 3])), tint(&lamp([40, 255, 60])));
        assert!(fire.x > 2.5 * fire.z);
        assert!(green.y > 4. * green.x);
        assert!((luma(fire) - luma(green)).abs() < 0.01);
    }
}
