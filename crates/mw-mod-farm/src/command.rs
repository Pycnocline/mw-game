//! 同一时刻先完成到期收成，再变更地块、天气与仓库。
use crate::{field::wild, FarmSystem};
use mw_crops::{PlotEnv, PlotEvent, WILD_TRAITS};
use mw_genome::Climate;
fn number<T: std::str::FromStr>(s: &str) -> Result<T, String> {
    s.parse().map_err(|_| "数值参数错误".into())
}
impl FarmSystem {
    fn crop(&self, id: &str) -> Result<u16, String> {
        id.strip_prefix("base:crop_")
            .and_then(|k| self.crops.index(k))
            .ok_or("未知作物".into())
    }
    pub(super) fn apply(&mut self, args: &[&str]) -> Result<(), String> {
        match args {
            ["plant", i, id, rest @ ..] if rest.len() <= 1 => {
                self.plant(
                    number(i)?,
                    self.crop(id)?,
                    rest.first().map(|v| (*v).into()),
                )?;
            }
            ["harvest", i] => {
                let pos: u8 = number(i)?;
                let p = self.plots.get_mut(&pos).ok_or("未种植")?;
                let crop = p.crop;
                let env = PlotEnv {
                    climate: self.climate,
                    watered: self.watered,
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
                .get_mut(&number(i)?)
                .ok_or("未种植")?
                .soil
                .feed_quarter(),
            ["cross", i] => {
                let index = number(i)?;
                self.empty(index)?;
                self.sticks
                    .insert(index, self.now.checked_add(30_000).ok_or("超出时间上限")?);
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
            ["shift", t, h] => self.house.set_shift(number(t)?, number(h)?)?,
            ["wild", kind] => {
                let (i, key) = match *kind {
                    "berry" => (0, "base:produce_berry"),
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
