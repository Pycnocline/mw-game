//! 工程单、积水与维修间物资。

/// 一件要交的东西：物品键（不带 `base:`）与总数。
pub type Requirement = (&'static str, u32);

/// 主路复明（提案第五节第一行）。
pub const LIGHTING: [Requirement; 3] = [("gear", 3), ("cable", 4), ("circuit", 1)];

/// 排水复通：两个维修组件的材料。
pub const DRAINAGE: [Requirement; 3] = [("iron_plate", 4), ("gear", 2), ("wire", 4)];

/// 维修间里的初始物资，整张地图只有这一份。超平坦地图上没有矿和树，
/// 搭产线和手工件的原料都从这里出。数量按两张工程单加一条齿轮线留了余量。
pub const LOCKER: [Requirement; 10] = [
    ("press", 1),
    ("generator", 1),
    ("chest", 2),
    ("pipe", 3),
    ("cable", 3),
    ("flow_tool", 1),
    ("coal", 8),
    ("iron_ingot", 24),
    ("wire", 14),
    ("glass", 1),
];

/// 一张工程单的交付进度。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ledger {
    needs: &'static [Requirement],
    delivered: Vec<u32>,
}

impl Ledger {
    /// 一张还没交过任何东西的工程单。
    pub fn new(needs: &'static [Requirement]) -> Self {
        Self {
            needs,
            delivered: vec![0; needs.len()],
        }
    }

    /// 各项的（物品键、已交、总数）。
    pub fn rows(&self) -> impl Iterator<Item = (&'static str, u32, u32)> + '_ {
        self.needs
            .iter()
            .zip(&self.delivered)
            .map(|(&(item, total), &have)| (item, have, total))
    }

    /// 还差几件 `item`；不在单上的为 0。
    pub fn need(&self, item: &str) -> u32 {
        self.rows()
            .find(|r| r.0 == item)
            .map_or(0, |(_, have, total)| total - have)
    }

    /// 交 `n` 件。超过缺口或不在单上时整笔拒收，什么也不变。
    pub fn deliver(&mut self, item: &str, n: u32) -> Result<(), &'static str> {
        if n == 0 || n > self.need(item) {
            return Err("超过缺口");
        }
        let i = self
            .needs
            .iter()
            .position(|r| r.0 == item)
            .ok_or("不在单上")?;
        self.delivered[i] += n;
        Ok(())
    }

    /// 全部交齐。
    pub fn complete(&self) -> bool {
        self.rows().all(|(_, have, total)| have == total)
    }

    /// 存档：每项已交数量。
    pub fn delivered(&self) -> &[u32] {
        &self.delivered
    }

    /// 读档：数量个数不符或超过总数时报错。
    pub fn restore(needs: &'static [Requirement], delivered: &[u32]) -> Result<Self, &'static str> {
        let fits =
            delivered.len() == needs.len() && needs.iter().zip(delivered).all(|(r, &d)| d <= r.1);
        fits.then(|| Self {
            needs,
            delivered: delivered.to_vec(),
        })
        .ok_or("工程单进度无效")
    }
}

/// 泵站初始积水，毫升。
pub const FLOODED_ML: u64 = 1_200_000;
/// 检修道开通的水位，毫升。
pub const DRY_ML: u64 = 300_000;
/// 水泵每游戏毫秒转移的毫升数（即每秒 10 升）。
pub const PUMP_ML_PER_MS: u64 = 10;

/// 抽水 `ms` 毫秒后的水位。降到开通线就停泵。
pub fn pump(water_ml: u64, ms: u64) -> u64 {
    water_ml
        .saturating_sub(ms.saturating_mul(PUMP_ML_PER_MS))
        .max(DRY_ML)
        .min(water_ml)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delivery_takes_exactly_the_gap_and_nothing_more() {
        let mut l = Ledger::new(&LIGHTING);
        l.deliver("gear", 2).unwrap();
        assert_eq!(l.need("gear"), 1);
        assert!(l.deliver("gear", 2).is_err(), "只差一件时不收两件");
        assert!(l.deliver("coal", 1).is_err());
        l.deliver("gear", 1).unwrap();
        l.deliver("cable", 4).unwrap();
        assert!(!l.complete());
        l.deliver("circuit", 1).unwrap();
        assert!(l.complete());
    }

    /// 提案第五节例一：抽 30 秒剩 900 升，停 20 秒不变，再抽到 300 升共转走 900 升。
    #[test]
    fn pause_keeps_the_level_and_pump_stops_at_the_line() {
        let at_30s = pump(FLOODED_ML, 30_000);
        assert_eq!(at_30s, 900_000);
        assert_eq!(pump(at_30s, 0), 900_000);
        assert_eq!(pump(at_30s, 60_000), DRY_ML);
        assert_eq!(pump(DRY_ML, 10_000), DRY_ML);
    }
}
