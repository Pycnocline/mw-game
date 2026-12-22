//! 以规则库的 v1 编码保存已付款的批次和实验。读取同一记录的剩余时间来预约精确唤醒。
use super::{Inventory, Rules, Station};
use mw_culture::{Lab, Vat};
use mw_genome::{read_genome, write_genome, Dec, Enc, Fallbacks, GeneBank, RewriteLog};
impl Station {
    pub fn save(&self) -> Vec<u8> {
        let mut e = Enc::new();
        e.u64(self.at)
            .u64(self.energy)
            .u64(self.serial)
            .u32(self.io.vat_w)
            .u32(self.io.lab_w)
            .u8(self.io.nutrient.into())
            .u32(self.io.stock.len() as u32);
        for (k, n) in &self.io.stock {
            e.str(k).u32(*n);
        }
        e.bytes(&self.bank.encode()).u32(self.genomes.len() as u32);
        for (g, female) in self.genomes.iter().zip(&self.female) {
            e.u8(u8::from(*female));
            write_genome(&mut e, self.r.schema, g);
        }
        e.u8(u8::from(self.pending_female)).u32(self.pick);
        self.vat.encode(&mut e);
        self.lab.encode(&mut e);
        e.finish()
    }
    pub fn load(bytes: &[u8]) -> Result<Self, String> {
        let mut d = Dec::new(bytes);
        let r = Rules::get()?;
        let at = d.u64()?;
        let energy = d.u64()?;
        let serial = d.u64()?;
        let mut io = Inventory::new();
        io.vat_w = d.u32()?;
        io.lab_w = d.u32()?;
        io.nutrient = match d.u8()? {
            0 => false,
            1 => true,
            _ => return Err("非法营养开关".into()),
        };
        for _ in 0..d.u32()? {
            let k = d.str()?.to_string();
            let n = d.u32()?;
            if !(1..=2_000_000).contains(&n) || io.stock.insert(k, n).is_some() {
                return Err("库存记录错误".into());
            }
        }
        let bank = GeneBank::decode_for(d.bytes()?, std::slice::from_ref(r.schema))?.0;
        let mut genomes = vec![];
        let count = d.u32()?;
        if count > 256 {
            return Err("个体槽超限".into());
        }
        let mut female = vec![];
        for _ in 0..count {
            female.push(d.u8()? != 0);
            genomes.push(read_genome(
                &mut d,
                r.schema,
                &Fallbacks::default(),
                &mut RewriteLog::default(),
            )?);
        }
        let pending_female = d.u8()? != 0;
        let pick = d.u32()?;
        let vat = Vat::decode(&mut d)?;
        let lab = Lab::decode(&mut d)?;
        d.finish()?;
        let mut s = Self {
            r,
            vat,
            lab,
            bank,
            genomes,
            female,
            pending_female,
            pick,
            io,
            at,
            energy,
            serial,
            vat_stall: None,
            lab_stall: None,
        };
        s.settle();
        if s.save() != bytes {
            return Err("培养状态尚未结算或版本不符".into());
        }
        Ok(s)
    }
    pub fn next_cycle(&self) -> Option<u64> {
        let mut e = Enc::new();
        self.vat.encode(&mut e);
        let bytes = e.finish();
        let mut d = Dec::new(&bytes);
        assert_eq!(d.u8(), Ok(1));
        let _header = (d.u64().unwrap(), d.u8().unwrap(), d.u8().unwrap());
        if d.u8().unwrap() != 0 {
            d.str().unwrap();
        }
        assert_eq!(d.u8(), Ok(1));
        let n = d.u32().unwrap();
        let _at = d.u64().unwrap();
        let fed = d.u8().unwrap() != 0;
        let elapsed = d.u64().unwrap();
        let growth = if n == 0 || fed && n >= self.r.vat.colony_cap {
            None
        } else {
            Some((if fed { 30000 } else { 60000 }) - elapsed)
        };
        let batch = (d.u8().unwrap() != 0 && self.vat_stall.is_none()).then(|| d.u64().unwrap());
        let lab = (self.lab.queued() != 0 && self.lab_stall.is_none()).then(|| {
            self.lab.encode(&mut e);
            let bytes = e.finish();
            assert_eq!(bytes[0], 1);
            // 版本、类型、两项标识、队长上限、时钟、序号、步骤和已付项数。
            const PREFIX: usize = 2 + 16 + 4 + 16 + 4 + 4;
            u64::from_le_bytes(bytes[PREFIX..PREFIX + 8].try_into().unwrap())
        });
        [growth, batch, lab].into_iter().flatten().min()
    }
}
