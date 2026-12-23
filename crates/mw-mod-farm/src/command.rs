//! 同一时刻先完成到期收成，再变更地块、天气与仓库。
//! 地块以“格”指定：旧版槽号（如 `3`）或坐标（如 `4,64,-2`）。
use crate::{field::wild, FarmSystem, Pos};
use mw_crops::{Greenhouse, PlotEnv, PlotEvent, Soil, Traits, WILD_TRAITS};
use mw_genome::Climate;
fn number<T: std::str::FromStr>(s: &str) -> Result<T, String> {
    s.parse().map_err(|_| "数值参数错误".into())
}
pub(super) fn cell(s: &str) -> Result<Pos, String> {
    if let Some((x, rest)) = s.split_once(',') {
        let (y, z) = rest.split_once(',').ok_or("坐标格式错误")?;
        return Ok(Pos::new(number(x)?, number(y)?, number(z)?));
    }
    Ok(Pos::slot(number(s)?))
}
impl FarmSystem {
    fn crop(&self, id: &str) -> Result<u16, String> {
        id.strip_prefix("base:crop_")
            .and_then(|k| self.crops.index(k))
            .ok_or("未知作物".into())
    }
    pub(super) fn apply(&mut self, args: &[&str]) -> Result<(), String> {
        if let Some(done) = self.module_command(args) {
            return done;
        }
        if let Some(done) = self.seed_command(args) {
            return done;
        }
        match args {
            ["plant", i, id, growth, fruit, resist] => {
                let traits = Traits {
                    growth: number(growth)?,
                    fruit: number(fruit)?,
                    resist: number(resist)?,
                };
                if traits.growth.max(traits.fruit).max(traits.resist) > mw_crops::TRAIT_MAX {
                    return Err("性状越界".into());
                }
                self.plant_with(cell(i)?, self.crop(id)?, traits, None)?;
            }
            ["unstick", i] => {
                self.sticks.remove(&cell(i)?).ok_or("没有空架")?;
            }
            ["plant", i, id, rest @ ..] if rest.len() <= 1 => {
                self.plant(cell(i)?, self.crop(id)?, rest.first().map(|v| (*v).into()))?;
            }
            ["harvest", i] => {
                let pos = cell(i)?;
                let watered = self.wet_now(pos);
                let climate = self.climate_at(pos);
                let p = self.plots.get_mut(&pos).ok_or("未种植")?;
                let crop = p.crop;
                let env = PlotEnv {
                    climate,
                    watered,
                    below2: p.below.as_deref(),
                };
                let Some(PlotEvent::Harvest { items, .. }) =
                    p.plot
                        .harvest(self.now, &self.crops, &mut p.soil, &env, 100)
                else {
                    return Err("尚未成熟".into());
                };
                self.produce(crop, items);
            }
            ["feed", i] => self
                .plots
                .get_mut(&cell(i)?)
                .ok_or("未种植")?
                .soil
                .feed_quarter(),
            ["cross", i] => {
                let pos = cell(i)?;
                self.empty(pos)?;
                self.sticks
                    .insert(pos, self.now.checked_add(30_000).ok_or("超出时间上限")?);
            }
            ["till", i] => {
                let pos = cell(i)?;
                if self.plots.contains_key(&pos) || self.tilled.contains_key(&pos) {
                    return Err("农田已占用".into());
                }
                self.tilled.insert(pos, Soil { nutrient: 100 });
            }
            ["untill", i] => {
                let pos = cell(i)?;
                let had = self.tilled.remove(&pos).is_some()
                    | self.plots.remove(&pos).is_some()
                    | self.sticks.remove(&pos).is_some();
                if !had {
                    return Err("无此耕地".into());
                }
            }
            ["clear", i] => {
                let pos = cell(i)?;
                let bed = self.plots.remove(&pos).ok_or("未种植")?;
                self.tilled.insert(pos, bed.soil);
            }
            ["weather", t, h, w] => {
                let c = Climate {
                    temp: number(t)?,
                    humid: number(h)?,
                };
                if c.temp > 4 || c.humid > 2 {
                    return Err("气候越界".into());
                }
                self.climate = c;
                self.watered = match *w {
                    "on" => true,
                    "off" => false,
                    _ => return Err("供水开关非法".into()),
                };
            }
            ["greenhouse", i, id, count, rest @ ..] if rest.len() <= 1 => {
                let slot = number(i)?;
                self.house
                    .set_slot(slot, self.crop(id)?, WILD_TRAITS, number(count)?, self.now)?;
                self.house.set_substrate(slot, rest.first().copied())?;
            }
            ["supply", f, w] => {
                self.stock.fertilizer = self
                    .stock
                    .fertilizer
                    .checked_add(number(f)?)
                    .ok_or("肥料过多")?;
                self.stock.water_micro = self
                    .stock
                    .water_micro
                    .checked_add(number(w)?)
                    .ok_or("水量过多")?;
            }
            ["controller", t] => {
                // 换控制器档位（3 档 8 槽、4 档 32 槽）：只在温室没有任何作物时允许，换后气候平移与养分池清零。
                let tier: u8 = number(t)?;
                if !matches!(tier, 3 | 4) {
                    return Err("控制器档位只有 3 与 4".into());
                }
                if !self.inspect()?.is_empty() {
                    return Err("温室里还有作物，不能换控制器".into());
                }
                self.house = Greenhouse::new(tier);
                // 模块跟着旧控制器一起拆下。
                self.gh_modules = Default::default();
                self.slots.clear();
            }
            ["shift", t, h] => self.house.set_shift(number(t)?, number(h)?)?,
            ["wild", kind] => {
                let (i, key) = match *kind {
                    "berry" => (0, "base:berry"),
                    "fiber" => (1, "base:fiber"),
                    _ => return Err("未知野生植物".into()),
                };
                let n = self.spots[i]
                    .harvest(&wild(i), self.now)
                    .map_err(|ms| format!("尚需 {ms} 毫秒"))?;
                *self.outputs.entry(key.into()).or_default() += u64::from(n);
            }
            ["take", key, n] => {
                let n: u64 = number(n)?;
                let count = self.outputs.get_mut(*key).ok_or("无此收成")?;
                if n == 0 || n > *count {
                    return Err("取货数量错误".into());
                }
                *count -= n;
                if *count == 0 {
                    self.outputs.remove(*key);
                }
            }
            _ => return Err("农田命令错误".into()),
        }
        Ok(())
    }
}
