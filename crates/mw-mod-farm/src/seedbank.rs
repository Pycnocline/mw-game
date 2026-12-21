//! 种子库与取种机、杂交机、定向杂交台：种子带三项性状，存在农场里，播种时按性状入田。
//! 规则全部来自 `mw_crops::bio_cls_machine_later`；这里只管库存、肥料扣减和确定性取点。
use crate::{field::Here, FarmSystem};
use mw_crops::bio_cls_machine_later::{
    breed, breeder_spend, extract_seed, synthesize, SYNTH_FERTILIZER_QUARTERS,
};
use mw_crops::{Offspring, Traits, TRAIT_MAX};
use mw_genome::KeyedRoller;

/// 种子库键：作物编号与三项性状。
pub(super) type SeedKey = (u16, u8, u8, u8);

fn key_of(crop: u16, t: Traits) -> SeedKey {
    (crop, t.growth, t.fruit, t.resist)
}
fn number<T: std::str::FromStr>(s: &str) -> Result<T, String> {
    s.parse().map_err(|_| "数值参数错误".into())
}

impl FarmSystem {
    fn seed_of(&self, a: &[&str]) -> Result<(u16, Traits), String> {
        let [id, g, f, r] = a else {
            return Err("种子参数错误".into());
        };
        let crop = id
            .strip_prefix("base:crop_")
            .and_then(|k| self.crops.index(k))
            .ok_or("未知作物")?;
        let t = Traits {
            growth: number(g)?,
            fruit: number(f)?,
            resist: number(r)?,
        };
        if t.growth.max(t.fruit).max(t.resist) > TRAIT_MAX {
            return Err("性状越界".into());
        }
        Ok((crop, t))
    }
    fn need_seed(&self, s: (u16, Traits)) -> Result<(), String> {
        let have = self.seeds.get(&key_of(s.0, s.1)).copied().unwrap_or(0);
        if have == 0 {
            return Err("种子库没有这种种子".into());
        }
        Ok(())
    }
    pub(super) fn add_seed(&mut self, o: Offspring) {
        *self.seeds.entry(key_of(o.crop, o.traits)).or_default() += 1;
    }
    /// 取出一粒种子，库存归零时删去条目。
    pub(super) fn take_seed(&mut self, s: (u16, Traits)) -> Result<(), String> {
        self.need_seed(s)?;
        let k = key_of(s.0, s.1);
        let n = self.seeds.get_mut(&k).ok_or("种子库没有这种种子")?;
        *n -= 1;
        if *n == 0 {
            self.seeds.remove(&k);
        }
        Ok(())
    }
    fn spend(&mut self, quarters: u32) -> Result<(), String> {
        self.stock.fertilizer = self
            .stock
            .fertilizer
            .checked_sub(quarters)
            .ok_or("肥料不足")?;
        Ok(())
    }
    /// 种子库命令；不属于这里的命令返回 `None`。
    pub(super) fn seed_command(&mut self, args: &[&str]) -> Option<Result<(), String>> {
        Some(match args {
            ["extract", id] => self.extract(id),
            ["breed", a @ ..] if a.len() == 8 => self.cross_seeds(&a[..4], &a[4..], false),
            ["synth", a @ ..] if a.len() == 8 => self.cross_seeds(&a[..4], &a[4..], true),
            ["sow", i, a @ ..] => self.sow(i, a),
            _ => return None,
        })
    }
    fn extract(&mut self, id: &str) -> Result<(), String> {
        let crop = id
            .strip_prefix("base:crop_")
            .and_then(|k| self.crops.index(k))
            .ok_or("未知作物")?;
        let produce = self.crops.defs[crop as usize].produce.clone();
        let have = self
            .outputs
            .get_mut(&produce)
            .ok_or("收获仓没有这种收获物")?;
        *have -= 1;
        if *have == 0 {
            self.outputs.remove(&produce);
        }
        self.add_seed(extract_seed(crop));
        Ok(())
    }
    fn cross_seeds(&mut self, a: &[&str], b: &[&str], directed: bool) -> Result<(), String> {
        let (a, b) = (self.seed_of(a)?, self.seed_of(b)?);
        self.need_seed(a)?;
        self.need_seed(b)?;
        if a == b && self.seeds[&key_of(a.0, a.1)] < 2 {
            return Err("同一种子杂交需要两粒".into());
        }
        let here = Here(self.climate);
        let child = if directed {
            self.spend(SYNTH_FERTILIZER_QUARTERS)?;
            synthesize(&self.crops, a, b, &here).ok_or("没有对应的杂交行")?
        } else {
            self.stock.fertilizer = breeder_spend(self.stock.fertilizer).ok_or("肥料不足")?;
            let mut rng = KeyedRoller {
                seed: self.seed,
                subject: (u64::from(a.0) << 32) | u64::from(b.0),
                event: self.now,
            };
            breed(&self.crops, a, b, &here, &mut rng)
        };
        self.add_seed(child);
        Ok(())
    }
    fn sow(&mut self, cell: &str, a: &[&str]) -> Result<(), String> {
        let s = self.seed_of(a)?;
        let pos = crate::command::cell(cell)?;
        self.empty(pos)?;
        self.take_seed(s)?;
        self.plant_with(pos, s.0, s.1, None)
    }
}
