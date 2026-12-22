//! 机器窗口的规范小端编码：版本字节在前，解码拒绝截断与多余字节。

use crate::machine_window::{
    GeneratorWindow, MachineWindow, MissingRow, OutageRow, RecipeRow, WindowState,
};
use crate::{GridHealth, MeterReadout};
use mw_mod_storage::PumpedReadout;

const VERSION: u8 = 9;

fn put_str(out: &mut Vec<u8>, s: &str) {
    out.extend((s.len() as u16).to_le_bytes());
    out.extend(s.as_bytes());
}

fn put_stacks<T: Copy>(out: &mut Vec<u8>, v: &[(String, T)], put: fn(&mut Vec<u8>, T)) {
    out.extend((v.len() as u16).to_le_bytes());
    for (k, n) in v {
        put_str(out, k);
        put(out, *n);
    }
}

impl MachineWindow {
    /// 编码为规范小端字节。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![VERSION, self.state as u8, self.reason];
        out.extend(self.rev.to_le_bytes());
        put_str(&mut out, &self.reason_item);
        out.extend((self.missing.len() as u16).to_le_bytes());
        for m in &self.missing {
            put_str(&mut out, &m.key);
            out.push(u8::from(m.fluid));
            out.extend(m.have.to_le_bytes());
            out.extend(m.need.to_le_bytes());
        }
        out.extend(self.progress.0.to_le_bytes());
        out.extend(self.progress.1.to_le_bytes());
        out.extend(self.energy.to_le_bytes());
        out.extend(self.faces.to_le_bytes());
        put_stacks(&mut out, &self.inputs, |o, n| o.extend(n.to_le_bytes()));
        put_stacks(&mut out, &self.outputs, |o, n| o.extend(n.to_le_bytes()));
        match &self.generator {
            None => out.push(0),
            Some(g) => {
                out.push(1 + u8::from(g.free));
                for v in [g.output.0, g.output.1, g.fuel.0, g.fuel.1] {
                    out.extend(v.to_le_bytes());
                }
                put_stacks(&mut out, &g.fuel_items, |o, n| o.extend(n.to_le_bytes()));
            }
        }
        out.push(u8::from(self.choice.is_some()));
        out.extend(self.choice.unwrap_or(0).to_le_bytes());
        out.extend((self.recipes.len() as u16).to_le_bytes());
        for r in &self.recipes {
            out.extend(r.id.to_le_bytes());
            put_stacks(&mut out, &r.inputs, |o, n| o.extend(n.to_le_bytes()));
            put_stacks(&mut out, &r.outputs, |o, n| o.extend(n.to_le_bytes()));
        }
        out.push(u8::from(self.valve.is_some()));
        let (now, default, max) = self.valve.unwrap_or_default();
        for v in [now, default, max] {
            out.extend(v.to_le_bytes());
        }
        out.push(u8::from(self.meter.is_some()));
        let reading = self.meter.unwrap_or_default();
        out.extend(reading.power.to_le_bytes());
        for v in reading.totals {
            out.extend(v.to_le_bytes());
        }
        out.extend(reading.health.demand.to_le_bytes());
        out.extend(reading.health.short.to_le_bytes());
        out.push(reading.health.shed.map_or(0, |c| c as u8 + 1));
        let rows = self.outages.as_deref().unwrap_or_default();
        out.push(u8::from(self.outages.is_some()));
        out.push(rows.len() as u8);
        for row in rows {
            out.extend(row.age_ms.to_le_bytes());
            for v in row.pos {
                out.extend(v.to_le_bytes());
            }
            out.push(u8::from(row.blackout));
        }
        out.push(u8::from(self.pumped.is_some()));
        if let Some(p) = &self.pumped {
            out.push(u8::from(p.formed));
            out.extend(p.head.to_le_bytes());
            for v in [p.water, p.stored_units, p.max_units, p.round_trip_permille] {
                out.extend(v.to_le_bytes());
            }
        }
        out
    }

    /// 解码并拒绝截断、未知版本与多余字节。
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader(bytes);
        if r.u8()? != VERSION {
            return Err("不支持的机器窗口版本".into());
        }
        let state = match r.u8()? {
            0 => WindowState::Running,
            1 => WindowState::Paused,
            2 => WindowState::Idle,
            _ => return Err("未知的窗口状态".into()),
        };
        let reason = r.u8()?;
        let rev = r.u64()?;
        let reason_item = r.str()?;
        let mut missing = Vec::new();
        for _ in 0..r.u16()? {
            let key = r.str()?;
            let fluid = match r.u8()? {
                0 => false,
                1 => true,
                _ => return Err("未知的缺料种类".into()),
            };
            missing.push(MissingRow {
                key,
                fluid,
                have: r.u32()?,
                need: r.u32()?,
            });
        }
        let progress = (r.u64()?, r.u64()?);
        let energy = r.u64()?;
        let faces = r.u16()?;
        let inputs = r.stacks(Reader::u32)?;
        let outputs = r.stacks(Reader::u32)?;
        let generator = match r.u8()? {
            0 => None,
            kind @ (1 | 2) => Some(GeneratorWindow {
                free: kind == 2,
                output: (r.u64()?, r.u64()?),
                fuel: (r.u64()?, r.u64()?),
                fuel_items: r.stacks(Reader::u64)?,
            }),
            _ => return Err("未知的发电机标记".into()),
        };
        let has_choice = r.u8()?;
        let choice_id = r.u32()?;
        let choice = match has_choice {
            0 => None,
            1 => Some(choice_id),
            _ => return Err("未知的配方选择标记".into()),
        };
        let mut recipes = Vec::new();
        for _ in 0..r.u16()? {
            recipes.push(RecipeRow {
                id: r.u32()?,
                inputs: r.stacks(Reader::u32)?,
                outputs: r.stacks(Reader::u32)?,
            });
        }
        let has_valve = r.u8()?;
        let valve = (r.u64()?, r.u64()?, r.u64()?);
        let valve = match has_valve {
            0 => None,
            1 => Some(valve),
            _ => return Err("阀门标记不对".into()),
        };
        let has_meter = r.u8()?;
        let reading = MeterReadout {
            power: r.u64()?,
            totals: [r.u64()?, r.u64()?, r.u64()?, r.u64()?],
            health: GridHealth {
                demand: r.u64()?,
                short: r.u64()?,
                shed: crate::meter_log::shed_class(r.u8()?)?,
            },
        };
        let meter = match has_meter {
            0 => None,
            1 => Some(reading),
            _ => return Err("计量表标记不对".into()),
        };
        let outages = r.outages()?;
        let pumped = r.pumped()?;
        if !r.0.is_empty() {
            return Err("机器窗口有多余数据".into());
        }
        Ok(Self {
            rev,
            state,
            reason,
            reason_item,
            missing,
            progress,
            energy,
            inputs,
            outputs,
            generator,
            recipes,
            choice,
            valve,
            meter,
            outages,
            pumped,
            faces,
        })
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        let (head, rest) = self.0.split_at_checked(n).ok_or("机器窗口被截断")?;
        self.0 = rest;
        Ok(head)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(
            self.take(2)?.try_into().map_err(|_| "长度")?,
        ))
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().map_err(|_| "长度")?,
        ))
    }
    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().map_err(|_| "长度")?,
        ))
    }
    fn outages(&mut self) -> Result<Option<Vec<OutageRow>>, String> {
        let flag = self.u8()?;
        let n = self.u8()?;
        if flag > 1 || (flag == 0 && n != 0) || usize::from(n) > crate::outage::SHOWN {
            return Err("断电记录标记不对".into());
        }
        let mut rows = Vec::with_capacity(usize::from(n));
        for _ in 0..n {
            let age_ms = self.u64()?;
            let mut pos = [0; 3];
            for v in &mut pos {
                *v = i32::from_le_bytes(self.u32()?.to_le_bytes());
            }
            let blackout = match self.u8()? {
                0 => false,
                1 => true,
                _ => return Err("停摆原因标记不对".into()),
            };
            rows.push(OutageRow {
                age_ms,
                pos,
                blackout,
            });
        }
        Ok((flag == 1).then_some(rows))
    }
    fn flag(&mut self) -> Result<bool, String> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err("蓄能站标记不对".into()),
        }
    }
    fn pumped(&mut self) -> Result<Option<PumpedReadout>, String> {
        if !self.flag()? {
            return Ok(None);
        }
        Ok(Some(PumpedReadout {
            formed: self.flag()?,
            head: self.u32()?,
            water: self.u64()?,
            stored_units: self.u64()?,
            max_units: self.u64()?,
            round_trip_permille: self.u64()?,
        }))
    }
    fn str(&mut self) -> Result<String, String> {
        let n = usize::from(self.u16()?);
        String::from_utf8(self.take(n)?.to_vec()).map_err(|_| "物品键不是文本".into())
    }
    fn stacks<T>(
        &mut self,
        num: fn(&mut Self) -> Result<T, String>,
    ) -> Result<Vec<(String, T)>, String> {
        let n = usize::from(self.u16()?);
        let mut v = Vec::with_capacity(n.min(self.0.len()));
        for _ in 0..n {
            v.push((self.str()?, num(self)?));
        }
        Ok(v)
    }
}
