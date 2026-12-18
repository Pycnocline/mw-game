use crate::{
    codec::{read_accs, version, write_accs},
    pen::{Phase, Resident},
    Pen,
};
use mw_genome::{Dec, Enc};

impl Pen {
    pub fn encode(&self, e: &mut Enc) {
        e.u8(1).u32(self.cells).u32(self.occupied());
        for a in &self.animals {
            let phase = match a.phase {
                Phase::Pregnant => 0,
                Phase::Young => 1,
                Phase::Ready => 2,
                Phase::Running => 3,
                Phase::Paused => 4,
                Phase::Idle => 5,
            };
            e.u16(a.species).u8(phase).u64(a.due);
            write_accs(e, &a.accs);
        }
    }
    pub fn decode(d: &mut Dec) -> Result<Self, String> {
        version(d)?;
        let mut p = Self::new(d.u32()?);
        let n = d.u32()?;
        if n > p.capacity() {
            return Err("overcrowded pen".into());
        }
        for _ in 0..n {
            let species = d.u16()?;
            let phase = match d.u8()? {
                0 => Phase::Pregnant,
                1 => Phase::Young,
                2 => Phase::Ready,
                3 => Phase::Running,
                4 => Phase::Paused,
                5 => Phase::Idle,
                _ => return Err("unknown animal phase".into()),
            };
            p.animals.push(Resident {
                species,
                phase,
                due: d.u64()?,
                accs: read_accs(d)?,
            });
        }
        Ok(p)
    }
}
