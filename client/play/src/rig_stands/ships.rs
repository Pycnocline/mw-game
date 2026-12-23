//! 航线上的货船和甲板上的集装箱：不是方块，按船的位置和朝向另摆造型。

use crate::game::VoxelGame;
use glam::{Quat, Vec3};
use mw_factory_host::ShipMark;
use mw_scene::voxel::rig::{crowd::Stand, Look, Placed};

/// 船和各色箱子的造型名。
const SHIP: &str = "cargo_ship";
const BOX: &str = "freight_box_";
const BOX_TONES: u64 = 6;
/// 船身中心离造型的西、下、北角多远；高度是吃水线。
const MIDDLE: Vec3 = Vec3::new(32., 3., 7.);
/// 水面离那一层的底多高。
const SURFACE: f32 = 0.9;
/// 甲板上头一箱的角，和相邻两箱的间隔。
const FIRST: Vec3 = Vec3::new(14.4, 7.5, 1.55);
const GAP: Vec3 = Vec3::new(6.31, 2.5, 2.6);
/// 甲板上一层横向几排、纵向几列。
const ROWS: u32 = 4;
const LONG: u32 = 6;
/// 起伏一回多久（毫秒）、上下多少格。
const SWELL_MS: u64 = 5_000;
const SWELL: f32 = 0.07;

/// 第 `n` 箱放在甲板哪里：先铺满一层再往上摞。
fn slot(n: u32) -> Vec3 {
    let (layer, cell) = (n / (ROWS * LONG), n % (ROWS * LONG));
    FIRST + GAP * Vec3::new((cell / ROWS) as f32, layer as f32, (cell % ROWS) as f32)
}

/// 一艘船连同它的箱子。`rig` 按名字给造型编号。
fn ship(mark: &ShipMark, now_ms: u64, rig: impl Fn(&str) -> Option<u32>) -> Vec<Stand> {
    let pose = mark.pose();
    let [x, z] = pose.heading;
    let tilt = Quat::from_rotation_y((-z).atan2(x) as f32);
    let wave = (now_ms % SWELL_MS) as f32 / SWELL_MS as f32 * std::f32::consts::TAU;
    let mut middle = Vec3::from(pose.at.map(|v| v as f32));
    middle.y += SURFACE + SWELL * wave.sin();
    // 来回两趟是同一艘船，编号不分先后。
    let ends =
        [mark.from.at, mark.to.at].map(|[x, y, z]| super::key(mw_world::BlockPos::new(x, y, z)));
    let id = ends[0] ^ ends[1] ^ 2;
    let seconds = (now_ms % super::WRAP_MS) as f32 / 1000.;
    let stand = |id: u64, rig: u32, corner: Vec3| Stand {
        id,
        rig,
        placed: Placed {
            at: (middle + tilt * (corner - MIDDLE)).to_array(),
            turns: 0,
            tilt,
            look: Look::Run,
            seconds,
            clock: seconds,
            light: [0, 255],
        },
    };
    let hull = rig(SHIP).map(|r| stand(id, r, Vec3::ZERO));
    let boxes = (0..mark.boxes).filter_map(|n| {
        let tone = u64::from(n).wrapping_mul(0x9e37_79b9) >> 7;
        let r = rig(&format!("{BOX}{}", tone % BOX_TONES))?;
        Some(stand(id.wrapping_add(u64::from(n) + 1), r, slot(n)))
    });
    hull.into_iter().chain(boxes).collect()
}

impl VoxelGame {
    /// 附近的货船，画面用。
    pub(super) fn ship_stands(&self, now_ms: u64) -> Vec<Stand> {
        let rig = |name: &str| self.models.rigs.find(name).map(|(at, _)| at);
        let ships = self.ships();
        ships.iter().flat_map(|m| ship(m, now_ms, rig)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_factory_host::Berth;

    #[test]
    fn a_turned_ship_keeps_its_middle_and_carries_its_boxes_along() {
        let berth = |turn| Berth {
            at: [100, 60, -40],
            turn,
        };
        let stands = |turn| {
            let mark = ShipMark {
                from: berth(turn),
                to: berth(turn),
                total_ms: 1,
                left_ms: 1,
                sailing: false,
                boxes: 30,
            };
            ship(&mark, 0, |_| Some(0))
        };
        for turn in 0..4 {
            let all = stands(turn);
            assert_eq!(all.len(), 31);
            let p = &all[0].placed;
            let middle = Vec3::from(p.at) + p.tilt * MIDDLE;
            assert!(middle.distance(Vec3::new(100.5, 60.9, -39.5)) < 1e-3);
            let [x, z] = berth(turn).heading();
            let bow = p.tilt * Vec3::X;
            assert!(bow.distance(Vec3::new(x as f32, 0., z as f32)) < 1e-4);
        }
    }

    #[test]
    fn the_default_pack_has_the_ship_and_every_box() {
        let pack = include_str!("../../../../assets/packs/default/models/rigs/port.json");
        let boxes = (0..BOX_TONES).map(|n| format!("{BOX}{n}"));
        for name in boxes.chain([SHIP.to_owned()]) {
            assert!(pack.contains(&format!("\"{name}\"")), "默认材质包缺 {name}");
        }
    }

    #[test]
    fn a_full_hold_fits_between_the_bridge_and_the_bow() {
        let last = (0..64).map(slot).fold(Vec3::ZERO, Vec3::max);
        assert!(last.x + 6. < 53. && last.z + 3. < 13. && last.y < 13.);
        let mut all: Vec<_> = (0..64)
            .map(|n| slot(n).to_array().map(f32::to_bits))
            .collect();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), 64);
    }
}
