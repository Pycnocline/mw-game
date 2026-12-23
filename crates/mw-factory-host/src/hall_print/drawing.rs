//! 画出来的图纸：整栋楼连屋顶造型都来自 `data/prints/` 下的数据文件，由 `tools/gen_campus_*.py` 生成。
//!
//! `last` 和 `terminal` 行与 Rust 里登记的一致。`= 方块名` 之后每行是一个长方体的两角 `x y z x y z`；
//! `+ 方块名 x y z` 是一台设备的主格，顶掉同一格原来的东西。坐标从西北下角数起。
//!
//! 加一张：脚本里多导出一栋，在 [`DRAWINGS`] 和 `HALL_PRINTS` 各加一行。

use super::{HallPrint, PrintCell};
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// 图纸上每一格放什么。
pub(super) type Layout = BTreeMap<PrintCell, &'static str>;

/// 一份数据文件，第一次用到时才读。
struct Drawing {
    id: &'static str,
    text: &'static str,
    layout: OnceLock<Layout>,
}

const fn file(id: &'static str, text: &'static str) -> Drawing {
    let layout = OnceLock::new();
    Drawing { id, text, layout }
}

macro_rules! drawing {
    ($id:literal) => {
        file(
            $id,
            include_str!(concat!("../../data/prints/", $id, ".txt")),
        )
    };
}

static DRAWINGS: [Drawing; 11] = [
    drawing!("car_press_hall"),
    drawing!("car_body_hall"),
    drawing!("car_paint_hall"),
    drawing!("car_power_hall"),
    drawing!("car_final_hall"),
    drawing!("ship_shop"),
    drawing!("ship_hall"),
    drawing!("water_shop"),
    drawing!("water_hall"),
    drawing!("solar_shop"),
    drawing!("solar_hall"),
];

/// 数据文件画的一张图纸。
const fn drawn(
    id: &'static str,
    terminal_block: &'static str,
    terminal: PrintCell,
    last: PrintCell,
) -> HallPrint {
    HallPrint {
        id,
        terminal_block,
        terminal,
        last,
        shell: |_| "plant_wall",
        fixtures: &[],
    }
}

const CAR: &str = "plant_terminal_car";
const SHIP: &str = "plant_terminal_ship";

/// 汽车厂区的五栋车间。
pub(super) const CAR_PRESS: HallPrint = drawn("car_press_hall", CAR, [34, 1, 74], [76, 21, 76]);
pub(super) const CAR_BODY: HallPrint = drawn("car_body_hall", CAR, [62, 1, 74], [130, 19, 76]);
pub(super) const CAR_PAINT: HallPrint = drawn("car_paint_hall", CAR, [40, 1, 76], [60, 33, 78]);
pub(super) const CAR_POWER: HallPrint = drawn("car_power_hall", CAR, [20, 1, 110], [46, 15, 112]);
pub(super) const CAR_FINAL: HallPrint = drawn("car_final_hall", CAR, [96, 1, 104], [194, 22, 106]);

/// 船台车间和造船厂房。
pub(super) const SHIP_SHOP: HallPrint = drawn("ship_shop", SHIP, [22, 1, 52], [40, 21, 54]);
pub(super) const SHIP_HALL: HallPrint = drawn("ship_hall", SHIP, [26, 1, 68], [62, 23, 70]);

const WATER: &str = "plant_terminal_water";

/// 净水车间：每种池子一座，起步用。
pub(super) const WATER_SHOP: HallPrint = drawn("water_shop", WATER, [16, 1, 34], [34, 14, 36]);
/// 净水厂房：四座沉淀池、八座曝气池、四组过滤罐、两台压滤机和两座蒸发塔。
pub(super) const WATER_HALL: HallPrint = drawn("water_hall", WATER, [28, 1, 60], [68, 17, 62]);

const SOLAR: &str = "plant_terminal_solar";

/// 光伏车间：常规片每道工序一台，起步用。
pub(super) const SOLAR_SHOP: HallPrint = drawn("solar_shop", SOLAR, [12, 1, 34], [30, 14, 36]);
/// 光伏厂房：常规片和高效片两条线，共用铸锭、切片和扩散。
pub(super) const SOLAR_HALL: HallPrint = drawn("solar_hall", SOLAR, [28, 1, 60], [68, 17, 62]);

/// 某张图纸的数据；不是画出来的返回 `None`。
pub(super) fn layout_of(id: &str) -> Option<&'static Layout> {
    let found = DRAWINGS.iter().find(|d| d.id == id)?;
    Some(found.layout.get_or_init(|| parse(found.text)))
}

fn numbers<const N: usize>(text: &str) -> [i32; N] {
    let mut n = text.split(' ').map(|v| v.parse().expect("图纸里是整数"));
    std::array::from_fn(|_| n.next().expect("图纸少了一个数"))
}

fn parse(text: &'static str) -> Layout {
    let mut out = Layout::new();
    let mut name = "";
    for line in text.lines() {
        if let Some(block) = line.strip_prefix("= ") {
            name = block;
        } else if let Some(stand) = line.strip_prefix("+ ") {
            let (what, at) = stand.split_once(' ').expect("设备行有坐标");
            out.insert(numbers(at), what);
        } else if line.starts_with(|c: char| c.is_ascii_digit()) {
            let [x0, y0, z0, x1, y1, z1] = numbers(line);
            for x in x0..=x1 {
                for y in y0..=y1 {
                    out.extend((z0..=z1).map(|z| ([x, y, z], name)));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hall_print::HALL_PRINTS;

    #[test]
    fn every_drawing_is_listed_with_its_own_size_and_terminal() {
        for d in &DRAWINGS {
            let print = HALL_PRINTS.iter().find(|p| p.id == d.id).unwrap();
            let line =
                |key: &str| numbers(d.text.lines().find_map(|l| l.strip_prefix(key)).unwrap());
            assert_eq!(print.last, line("last "), "{}", d.id);
            assert_eq!(print.terminal, line("terminal "), "{}", d.id);
        }
    }
}
