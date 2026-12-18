#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct Climate {
    pub temp: u8,
    pub humid: u8,
}

impl Climate {
    pub fn shifted(self, dt: i8, dh: i8) -> Self {
        Self {
            temp: self.temp.saturating_add_signed(dt).min(4),
            humid: self.humid.saturating_add_signed(dh).min(2),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct Window {
    pub temp: u8,
    pub temp_tol: u8,
    pub humid: u8,
    pub humid_tol: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvMiss {
    TempLow(u8),
    TempHigh(u8),
    HumidLow(u8),
    HumidHigh(u8),
}

impl Window {
    pub fn widened(self, extra: u8) -> Self {
        Self {
            temp_tol: self.temp_tol.saturating_add(extra),
            humid_tol: self.humid_tol.saturating_add(extra),
            ..self
        }
    }

    pub fn check(&self, c: Climate) -> Result<(), Vec<EnvMiss>> {
        let mut misses = Vec::new();
        let t_min = self.temp.saturating_sub(self.temp_tol);
        let t_max = self.temp.saturating_add(self.temp_tol).min(4);
        let h_min = self.humid.saturating_sub(self.humid_tol);
        let h_max = self.humid.saturating_add(self.humid_tol).min(2);
        if c.temp < t_min {
            misses.push(EnvMiss::TempLow(t_min - c.temp));
        } else if c.temp > t_max {
            misses.push(EnvMiss::TempHigh(c.temp - t_max));
        }
        if c.humid < h_min {
            misses.push(EnvMiss::HumidLow(h_min - c.humid));
        } else if c.humid > h_max {
            misses.push(EnvMiss::HumidHigh(c.humid - h_max));
        }
        if misses.is_empty() {
            Ok(())
        } else {
            Err(misses)
        }
    }
}
