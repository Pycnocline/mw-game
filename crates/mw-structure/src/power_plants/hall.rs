//! 大型发电设备外面那座厂房的模块图（暂定造型）：池式大堆芯配反应堆大楼，整机机组配汽机厂房一跨。
//!
//! 坐标和设备蓝图一样，控制器在原点、朝北，设备在它后面（+z）。模块只管设备以外的格子：
//! 和设备重合的格子由调用方去掉。厂房不影响设备成形，玩家可以随意改建。
//!
//! 反应堆大楼：31×31 的方座，墙高 14，上面一圈圆筒，顶上开玻璃天窗。地面与池沿下沿齐平，
//! 池子里的土一并挖掉。外壳全用不漏的厂房件，屋顶四角各一台排风扇，门边有厂房终端。
//!
//! 汽机厂房：机组轴线与运行层平齐，下半截沉在地下室里，冷凝水管走地下室；屋顶中间一条采光天窗。

use super::grand_turbine::{solid, GRAND_TURBINE_ID};
use super::pool::{CENTRE_Z, FLOOR_Y, POOL_ID, WALL_R2, WATER_R2};
use std::collections::BTreeMap;

const WALL: &str = "base:plant_wall";
const TRIM: &str = "base:plant_housing";
const ROOF: &str = "base:plant_roof";
const GLASS: &str = "base:plant_glass";
const BAND: &str = "base:plant_window_band";
const COLUMN: &str = "base:plant_column";
const TRUSS: &str = "base:plant_truss";
const CONCRETE: &str = "base:concrete";
const GRATE: &str = "base:floor_grate";
const RAIL: &str = "base:fence_steel";
const LIGHT: &str = "base:vault_panel_lit_bright";
const SHUTTER: &str = "base:door_shutter";
const FAN: &str = "base:plant_exhaust";
const TERMINAL: &str = "base:plant_terminal_reactor";

/// 厂房的一格：相对控制器的位置，和要放的方块；`None` 是要挖空的。
pub type HallCell = ([i32; 3], Option<&'static str>);

/// 这种设备外面的厂房，按位置排序、每格只出现一次；没有配套厂房的设备返回 `None`。
pub fn hall_cells(blueprint: &str) -> Option<Vec<HallCell>> {
    let mut sketch = Sketch::default();
    match blueprint {
        POOL_ID => reactor_building(&mut sketch),
        GRAND_TURBINE_ID => turbine_hall(&mut sketch),
        _ => return None,
    }
    Some(sketch.0.into_iter().collect())
}

/// 画到一半的厂房，后画的盖掉先画的。
#[derive(Default)]
struct Sketch(BTreeMap<[i32; 3], Option<&'static str>>);

impl Sketch {
    fn put(&mut self, at: [i32; 3], block: &'static str) {
        self.0.insert(at, Some(block));
    }

    fn fill(&mut self, min: [i32; 3], max: [i32; 3], block: Option<&'static str>) {
        for x in min[0]..=max[0] {
            for y in min[1]..=max[1] {
                for z in min[2]..=max[2] {
                    self.0.insert([x, y, z], block);
                }
            }
        }
    }

    /// 四面墙，不含顶和底。
    fn walls(&mut self, min: [i32; 3], max: [i32; 3], block: &'static str) {
        let ([x0, y0, z0], [x1, y1, z1]) = (min, max);
        for z in [z0, z1] {
            self.fill([x0, y0, z], [x1, y1, z], Some(block));
        }
        for x in [x0, x1] {
            self.fill([x, y0, z0], [x, y1, z1], Some(block));
        }
    }

    /// 墙上每隔 `pitch` 格一根立柱，四角必有。
    fn pillars(&mut self, min: [i32; 3], max: [i32; 3], pitch: usize) {
        let ([x0, y0, z0], [x1, y1, z1]) = (min, max);
        for x in (x0..=x1).step_by(pitch).chain([x1]) {
            for z in [z0, z1] {
                self.fill([x, y0, z], [x, y1, z], Some(COLUMN));
            }
        }
        for z in (z0..=z1).step_by(pitch).chain([z1]) {
            for x in [x0, x1] {
                self.fill([x, y0, z], [x, y1, z], Some(COLUMN));
            }
        }
    }

    /// 前墙正中的卷帘门，三格宽四格高，带门框。
    fn gate(&mut self, z: i32) {
        self.fill([-2, 0, z], [2, 4, z], Some(TRIM));
        self.fill([-1, 0, z], [1, 3, z], Some(SHUTTER));
    }
}

/// 反应堆大楼的墙离池中心几格。
const HALF: i32 = 15;
/// 方座的屋顶高度。
const EAVES: i32 = 14;
/// 圆筒的顶高。
const CROWN: i32 = 21;
/// 圆筒内沿、外沿、天窗的半径平方。
const DRUM_IN_R2: i32 = 110;
const DRUM_OUT_R2: i32 = 132;
const SKYLIGHT_R2: i32 = 50;

fn reactor_building(s: &mut Sketch) {
    let (x0, x1) = (-HALF, HALF);
    let (z0, z1) = (CENTRE_Z - HALF, CENTRE_Z + HALF);
    s.fill([x0, 0, z0], [x1, EAVES - 1, z1], None);
    s.fill([x0, -1, z0], [x1, -1, z1], Some(CONCRETE));
    s.walls([x0, 0, z0], [x1, EAVES - 1, z1], WALL);
    s.walls([x0, 0, z0], [x1, 1, z1], CONCRETE);
    s.walls([x0, 8, z0], [x1, 10, z1], BAND);
    s.pillars([x0, 0, z0], [x1, EAVES - 1, z1], 5);
    s.walls([x0, EAVES, z0], [x1, EAVES + 1, z1], TRIM);
    s.fill([x0 + 1, EAVES, z0 + 1], [x1 - 1, EAVES, z1 - 1], Some(ROOF));
    for x in x0..=x1 {
        for z in -HALF..=HALF {
            let (r2, back) = (x * x + z * z, z + CENTRE_Z);
            if r2 <= WATER_R2 {
                s.fill([x, FLOOR_Y + 1, back], [x, -1, back], None);
            } else if r2 <= WALL_R2 {
                // 池壁归设备。
                s.0.remove(&[x, -1, back]);
            }
            if r2 <= DRUM_IN_R2 {
                s.fill([x, EAVES, back], [x, CROWN - 1, back], None);
            } else if r2 <= DRUM_OUT_R2 {
                s.fill([x, EAVES, back], [x, CROWN - 1, back], Some(TRIM));
                s.fill([x, EAVES + 2, back], [x, EAVES + 4, back], Some(GLASS));
            }
            if r2 <= DRUM_OUT_R2 {
                let sky = r2 <= SKYLIGHT_R2;
                s.put([x, CROWN, back], if sky { GLASS } else { ROOF });
            }
        }
    }
    for x in [-12, 12] {
        for z in [CENTRE_Z - 12, CENTRE_Z + 12] {
            s.put([x, EAVES, z], FAN);
        }
    }
    // 后墙内侧的看台，左边一道台阶上去。
    s.fill([-6, 6, z1 - 3], [x1 - 1, 6, z1 - 1], Some(GRATE));
    s.fill([-6, 7, z1 - 3], [x1 - 1, 7, z1 - 3], Some(RAIL));
    for step in 0..=6 {
        s.fill(
            [step - 13, step, z1 - 2],
            [step - 13, step, z1 - 1],
            Some(GRATE),
        );
    }
    s.fill([-6, 7, z1 - 2], [-6, 7, z1 - 1], None);
    for z in (z0 + 5..z1).step_by(5) {
        for x in [x0 + 1, x1 - 1] {
            s.put([x, 5, z], LIGHT);
            s.put([x, EAVES - 1, z], LIGHT);
        }
    }
    for (x, z) in [(0, -10), (0, 10), (-10, 0), (10, 0)] {
        s.put([x, CROWN - 2, z + CENTRE_Z], LIGHT);
    }
    s.gate(z0);
    s.put([5, 0, z0 + 1], TRIM);
    s.put([5, 1, z0 + 1], TERMINAL);
}

/// 汽机厂房半宽、前后墙、地下室地面、屋顶。
const SIDE: i32 = 11;
const FRONT: i32 = -6;
const BACK: i32 = 59;
const CELLAR: i32 = -8;
const TOP: i32 = 12;

fn turbine_hall(s: &mut Sketch) {
    let (x0, x1) = (-SIDE, SIDE);
    s.fill([x0, CELLAR + 1, FRONT], [x1, TOP - 1, BACK], None);
    s.fill([x0, CELLAR, FRONT], [x1, CELLAR, BACK], Some(CONCRETE));
    s.walls([x0, CELLAR + 1, FRONT], [x1, 1, BACK], CONCRETE);
    s.walls([x0, 2, FRONT], [x1, TOP - 1, BACK], WALL);
    s.walls([x0, 4, FRONT], [x1, 8, BACK], BAND);
    s.pillars([x0, 0, FRONT], [x1, TOP - 1, BACK], 6);
    s.walls([x0, TOP, FRONT], [x1, TOP + 1, BACK], TRIM);
    s.fill(
        [x0 + 1, TOP, FRONT + 1],
        [x1 - 1, TOP, BACK - 1],
        Some(ROOF),
    );
    // 运行层：机组四周铺平，机组自己占的地方空出来。
    for x in x0 + 1..x1 {
        for z in FRONT + 1..BACK {
            if !solid([x, -1, z]) {
                s.put([x, -1, z], TRIM);
            }
        }
    }
    // 天窗：屋顶正中掀开七格宽的一条，抬高两格。
    let (from, to) = (FRONT + 4, BACK - 4);
    s.fill([-4, TOP, from], [4, TOP + 2, to], None);
    s.walls([-4, TOP, from], [4, TOP + 2, to], GLASS);
    s.fill([-4, TOP + 3, from], [4, TOP + 3, to], Some(ROOF));
    for z in (FRONT + 6..BACK).step_by(6) {
        s.fill([x0 + 1, TOP - 1, z], [x1 - 1, TOP - 1, z], Some(TRUSS));
        for x in [-7, 7] {
            s.put([x, TOP - 2, z], LIGHT);
        }
        for x in [x0 + 1, x1 - 1] {
            s.put([x, -3, z], LIGHT);
        }
    }
    // 机座：两排墩子托着机组，正下方留给冷凝水管。
    for z in (4..=52).step_by(6) {
        for x in [-2, 2] {
            for y in CELLAR + 1..-1 {
                if solid([x, y, z]) {
                    break;
                }
                s.put([x, y, z], CONCRETE);
            }
        }
    }
    // 下地下室的台阶，开口三面有栏杆。
    for step in 0..=5 {
        let z = FRONT + 2 + step;
        s.fill([8, -1, z], [9, -1, z], None);
        s.fill([8, CELLAR + 1, z], [9, -2 - step, z], Some(CONCRETE));
        s.put([7, 0, z], RAIL);
    }
    s.fill([7, 0, FRONT + 8], [10, 0, FRONT + 8], Some(RAIL));
    s.gate(FRONT);
}
