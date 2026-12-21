//! 按站点时钟结算农区：到期事件按（时刻，格子编号）顺序处理，成熟即收获，空地即补种。
use super::{Cell, FarmManager};
use mw_crops::{CropTable, Plot, PlotEnv, PlotEvent, PlotState, Soil, WILD_TRAITS};
use mw_genome::Climate;
use std::sync::OnceLock;

/// 每次补种用肥，1/4 份。
const REPLANT_FERT: u32 = 1;
/// 每次收获用水，微份。
const HARVEST_WATER: u32 = 30;
/// 暂定：树的成材时间与出材。
const TREE_MS: u64 = 300_000;
const TREE_LOGS: u64 = 4;
/// 树苗、它长成后出的原木、收回的树苗物品（只有枫树有自己的树苗物品，其余是普通树苗）。
const TREES: [(&str, &str, &str); 4] = [
    ("base:sapling_oak", "base:log", "base:sapling"),
    ("base:sapling_birch", "base:log_birch", "base:sapling"),
    ("base:sapling_pine", "base:log_pine", "base:sapling"),
    ("base:sapling_maple", "base:log_maple", "base:sapling_maple"),
];
/// 农区按温和气候结算。
const ENV: PlotEnv<'static> = PlotEnv {
    climate: Climate { temp: 2, humid: 1 },
    watered: true,
    below2: None,
};

fn table() -> &'static CropTable {
    static TABLE: OnceLock<CropTable> = OnceLock::new();
    TABLE.get_or_init(|| {
        CropTable::from_json(include_str!("../../data/crops.json")).expect("内置作物表合法")
    })
}
pub(super) fn crop(name: &str) -> Option<u16> {
    table().index(name.strip_prefix("base:crop_")?)
}
pub(super) fn tree(name: &str) -> Option<(&'static str, &'static str, &'static str)> {
    TREES.into_iter().find(|t| t.0 == name)
}
/// 一个作物区可选的名字（林木区是树苗，作物区是作物），按固定顺序，供窗口轮换。
pub fn zone_choices(trees: bool) -> Vec<String> {
    if trees {
        TREES.iter().map(|t| t.0.to_owned()).collect()
    } else {
        table()
            .defs
            .iter()
            .map(|d| format!("base:crop_{}", d.id))
            .collect()
    }
}
fn soil() -> Soil {
    Soil { nutrient: 100 }
}

impl FarmManager {
    /// 下一个到期时刻；都在等水等肥时没有。
    pub(super) fn next_due(&self) -> Option<u64> {
        self.cells
            .iter()
            .filter_map(|c| match c {
                Cell::Empty => None,
                Cell::Tree(due) => Some(*due),
                Cell::Crop(p) => match p.state() {
                    PlotState::Growing { due_ms, .. } => Some(due_ms),
                    _ => None,
                },
            })
            .filter(|due| *due > self.now)
            .min()
    }
    pub(super) fn settle(&mut self, to: u64) {
        loop {
            self.work();
            match self.next_due() {
                Some(due) if due <= to => self.now = due,
                _ => break,
            }
        }
        self.now = to;
    }
    /// 当前时刻能做的事按格子编号做一遍。
    fn work(&mut self) {
        let (now, len, zones) = (self.now, self.cells.len(), self.zones.len());
        for i in 0..len {
            if zones == 0 {
                break;
            }
            let zone = &self.zones[i * zones / len];
            let Some(choice) = zone.choice.clone() else {
                continue;
            };
            match &mut self.cells[i] {
                Cell::Crop(plot) => {
                    plot.advance_to(now, table(), &mut soil(), &ENV, 100, false);
                    if plot.state() == PlotState::Mature && self.water_micro >= HARVEST_WATER {
                        let got = plot.harvest(now, table(), &mut soil(), &ENV, 100);
                        if let Some(PlotEvent::Harvest { items, .. }) = got {
                            let produce = table().defs[plot.crop() as usize].produce.clone();
                            self.water_micro -= HARVEST_WATER;
                            *self.outputs.entry(produce).or_default() += u64::from(items);
                            self.cells[i] = Cell::Empty;
                        }
                    }
                }
                Cell::Tree(due) if *due <= now && self.water_micro >= HARVEST_WATER => {
                    if let Some((_, log, sapling)) = tree(&choice) {
                        self.water_micro -= HARVEST_WATER;
                        *self.outputs.entry(log.into()).or_default() += TREE_LOGS;
                        *self.outputs.entry(sapling.into()).or_default() += 1;
                        self.cells[i] = Cell::Empty;
                    }
                }
                _ => {}
            }
            if self.cells[i] == Cell::Empty && self.fertilizer >= REPLANT_FERT {
                let planted = if self.zones[i * zones / len].trees {
                    now.checked_add(TREE_MS).map(Cell::Tree)
                } else {
                    crop(&choice).map(|c| {
                        let mut plot = Plot::plant(c, WILD_TRAITS, now);
                        plot.advance_to(now, table(), &mut soil(), &ENV, 100, false);
                        Cell::Crop(plot)
                    })
                };
                if let Some(cell) = planted {
                    self.fertilizer -= REPLANT_FERT;
                    self.cells[i] = cell;
                }
            }
        }
    }
}
