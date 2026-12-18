use super::*;
use crate::codec::{Dec, Enc};

impl Reactor {
    pub fn encode(&self) -> Vec<u8> {
        let mut e = Enc::new(2);
        e.byte(self.fuel as u8);
        e.byte(self.booster as u8);
        let t = &self.tanks;
        for v in [
            t.fuel_ul,
            t.coolant_ul,
            t.booster_ul,
            t.waste_room_ul,
            self.fuel_credit,
            self.coolant_credit,
            self.booster_credit,
        ] {
            e.word(v)
        }
        e.byte(self.rate_tenths);
        e.finish()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let mut d = Dec::new(bytes, 2)?;
        let fuel = d.byte()? as usize;
        let booster = d.flag()?;
        if fuel >= FUELS.len() {
            return Err(DecodeError::Invalid);
        }
        let tanks = Tanks {
            fuel_ul: d.word()?,
            coolant_ul: d.word()?,
            booster_ul: d.word()?,
            waste_room_ul: d.word()?,
        };
        let fuel_credit = d.word()?;
        let coolant_credit = d.word()?;
        let booster_credit = d.word()?;
        let rate_tenths = d.byte()?;
        let value = fuel::value(fuel, booster);
        if fuel_credit >= value
            || coolant_credit >= 100
            || booster_credit >= value * 10
            || !booster && booster_credit != 0
            || rate_tenths >= 10
        {
            return Err(DecodeError::Invalid);
        }
        d.finish()?;
        Ok(Self {
            fuel,
            booster,
            tanks,
            fuel_credit,
            coolant_credit,
            booster_credit,
            rate_tenths,
        })
    }
}
