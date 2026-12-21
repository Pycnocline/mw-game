use crate::{world_ore::outcrop_id, Part, RegionTable, TableError, DEFAULT_OUTCROP_COLUMNS};
use mw_worldgen::{
    hash::{below, hash2},
    ores::{Deposit, DepositKind, DepositSource, Outcrop},
    palette::BlockId,
    terrain::HeightSource,
};

#[derive(Clone, Debug)]
pub struct RegionDeposits {
    kinds: Vec<DepositKind>,
    cell: i64,
    margin: i64,
    present_percent: u64,
    salt: u32,
}

impl RegionDeposits {
    /// 区块阶段使用的标准单元、边距与出现率。
    pub fn standard(
        t: &RegionTable,
        resolve: &dyn Fn(&str) -> Option<BlockId>,
    ) -> Result<Self, TableError> {
        Self::from_table(
            t,
            resolve,
            crate::DEPOSIT_CELL,
            crate::DEPOSIT_MARGIN,
            crate::DEPOSIT_PRESENT,
        )
    }

    pub fn from_table(
        t: &RegionTable,
        resolve: &dyn Fn(&str) -> Option<BlockId>,
        cell: i64,
        margin: i64,
        present_percent: u64,
    ) -> Result<Self, TableError> {
        t.check()?;
        if margin < 0 || cell <= margin.saturating_mul(2) || present_percent > 100 {
            return Err(TableError(format!("{}矿床间距或存在率无效", t.name())));
        }
        let id = |name: &str| {
            resolve(name).ok_or_else(|| TableError(format!("{}未登记方块 {name}", t.name())))
        };
        let part = |p: &Part| Ok::<_, TableError>((id(&p.0)?, p.1));
        let mut kinds = vec![];
        for k in &t.kinds {
            let name = match (&k.outcrop, outcrop_id(&k.main.0)) {
                (Some(n), _) => n.clone(),
                (None, Some(n)) => n.strip_prefix("base:").unwrap_or(&n).to_owned(),
                (None, None) => "outcrop_generic".to_owned(),
            };
            let count = k.outcrop_count.unwrap_or(DEFAULT_OUTCROP_COLUMNS) as usize;
            kinds.push(DepositKind {
                weight: k.weight,
                y_min: k.y.0,
                y_max: k.y.1,
                radius: k.radius,
                main: part(&k.main)?,
                companions: k.companions.iter().map(part).collect::<Result<_, _>>()?,
                trace: k.trace.as_ref().map(part).transpose()?,
                root: id(&format!("ore_root_{}", k.root))?,
                outcrop: Some(Outcrop {
                    block: id(&name)?,
                    count,
                }),
            });
        }
        Ok(Self {
            kinds,
            cell,
            margin,
            present_percent,
            salt: t.salt(),
        })
    }
}

impl DepositSource for RegionDeposits {
    fn kinds(&self) -> &[DepositKind] {
        &self.kinds
    }

    fn anchors_in(
        &self,
        seed: i64,
        height: &dyn HeightSource,
        x0: i64,
        z0: i64,
        x1: i64,
        z1: i64,
    ) -> Vec<Deposit> {
        let mut anchors = vec![];
        let total: u64 = self.kinds.iter().map(|k| u64::from(k.weight)).sum();
        if total == 0 {
            return anchors;
        }
        let span = (self.cell - 2 * self.margin) as u64;
        for cz in z0.div_euclid(self.cell)..=z1.div_euclid(self.cell) {
            for cx in x0.div_euclid(self.cell)..=x1.div_euclid(self.cell) {
                let draw = |slot, n| below(hash2(seed, self.salt + slot, cx, cz), n);
                if draw(0, 100) >= self.present_percent {
                    continue;
                }
                let at = |cell: i64, slot| {
                    i64::try_from(
                        i128::from(cell) * i128::from(self.cell)
                            + i128::from(self.margin)
                            + i128::from(draw(slot, span)),
                    )
                    .ok()
                };
                let (Some(x), Some(z)) = (at(cx, 1), at(cz, 2)) else {
                    continue;
                };
                if !(x0..=x1).contains(&x) || !(z0..=z1).contains(&z) {
                    continue;
                }
                let mut roll = draw(3, total);
                let Some(kind) = self.kinds.iter().position(|k| {
                    if roll < u64::from(k.weight) {
                        return true;
                    }
                    roll -= u64::from(k.weight);
                    false
                }) else {
                    continue;
                };
                let k = &self.kinds[kind];
                let top = height.surface(seed, x, z).saturating_sub(4).min(k.y_max);
                if top < k.y_min {
                    continue;
                }
                let y = k.y_min + draw(4, (top - k.y_min + 1) as u64) as i64;
                anchors.push(Deposit { x, y, z, kind });
            }
        }
        anchors
    }
}
