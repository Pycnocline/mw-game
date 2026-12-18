use crate::{
    codec::{flag, read_accs, version, write_accs},
    BeeRules, Hive, Mods, Queen,
};
use mw_genome::{read_genome, write_genome, Dec, Enc, Fallbacks, RewriteLog, Schema};
use serde_json::json;

// A self-contained schema lets decode work before the active data pack is
// loaded. When replacing the schema, decode_for remaps both parents by id.
fn schema_record(s: &Schema) -> String {
    let loci = s
        .loci
        .iter()
        .map(|l| {
            let alleles = l
                .alleles
                .iter()
                .map(|a| json!({"id":a.id,"dominant":a.dominant}))
                .collect::<Vec<_>>();
            json!({"id":l.id,"ordered":l.ordered,"alleles":alleles})
        })
        .collect::<Vec<_>>();
    json!({"kind":s.kind,"loci":loci}).to_string()
}

impl Hive {
    pub fn encode(&self, e: &mut Enc) {
        let m = self.mods;
        e.u8(1)
            .u64(self.id)
            .u64(self.seed)
            .u8(u8::from(self.industrial))
            .u8(m.yield_n)
            .u8(u8::from(m.life))
            .u8(m.temp as u8)
            .u8(m.humid as u8)
            .u8(u8::from(m.looped))
            .u32(self.life)
            .u64(self.at)
            .u8(u8::from(self.running))
            .u32(self.progress)
            .u64(self.births)
            .u8(u8::from(self.stalled));
        write_accs(e, &self.accs);
        e.u8(u8::from(self.active.is_some()));
        if let Some((q, s)) = &self.active {
            e.str(&schema_record(s));
            write_genome(e, s, &q.genome);
            write_genome(e, s, &q.mate);
        }
    }

    pub fn decode(d: &mut Dec) -> Result<Self, String> {
        Self::read(d, None, &Fallbacks::default(), &mut RewriteLog::default())
    }

    pub fn decode_for(
        d: &mut Dec,
        r: &BeeRules,
        fb: &Fallbacks,
        log: &mut RewriteLog,
    ) -> Result<Self, String> {
        Self::read(d, Some(r), fb, log)
    }

    fn read(
        d: &mut Dec,
        r: Option<&BeeRules>,
        fb: &Fallbacks,
        log: &mut RewriteLog,
    ) -> Result<Self, String> {
        version(d)?;
        let id = d.u64()?;
        let seed = d.u64()?;
        let industrial = flag(d)?;
        let mods = Mods {
            yield_n: d.u8()?,
            life: flag(d)?,
            temp: d.u8()? as i8,
            humid: d.u8()? as i8,
            looped: flag(d)?,
        };
        mods.validate()?;
        let life = d.u32()?;
        let at = d.u64()?;
        let running = flag(d)?;
        let progress = d.u32()?;
        let births = d.u64()?;
        let stalled = flag(d)?;
        let accs = read_accs(d)?;
        let present = flag(d)?;
        if (!industrial && mods != Mods::default())
            || (!running && progress != 0)
            || (running && !present)
            || (life > 0) != present
            || u64::from(progress) > at
            || r.is_some_and(|v| progress >= v.cycle_ms)
        {
            return Err("inconsistent hive".into());
        }
        let active = if present {
            let saved = Schema::from_json(d.str()?)?;
            if saved.kind != "bee"
                || [
                    "species",
                    "work",
                    "life",
                    "fecundity",
                    "temp_tol",
                    "humid_tol",
                ]
                .iter()
                .any(|id| saved.locus(id).is_none())
            {
                return Err("invalid hive schema".into());
            }
            let s = r.map_or(saved, |v| v.schema.clone());
            let mut pending = RewriteLog::default();
            let genome = read_genome(d, &s, fb, &mut pending)?;
            let mate = read_genome(d, &s, fb, &mut pending)?;
            for (key, n) in pending.rows {
                let total = log.rows.entry(key).or_default();
                *total = total.saturating_add(n);
            }
            Some((Queen { genome, mate }, s))
        } else {
            None
        };
        Ok(Self {
            id,
            seed,
            industrial,
            mods,
            life,
            at,
            running,
            progress,
            births,
            stalled,
            accs,
            active,
        })
    }
}
