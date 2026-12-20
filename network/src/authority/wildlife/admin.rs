//! 权限及回执由命令入口检查。直接修改同步与存档使用的环境，绝对模拟时间不回拨。
use super::Wildlife;
use crate::authority::srv_cmd::ServerTimeOp;
use anyhow::{anyhow, Context, Result};
use mw_world::environment::{WEATHER_CLEAR, WEATHER_RAIN, WEATHER_THUNDER};

impl Wildlife {
    pub(in crate::authority) fn adjust_time(&mut self, op: ServerTimeOp) -> Result<(u64, String)> {
        let view = self.env.env.view(&self.weather);
        let day = view.day_length_ms as f64;
        let current = 24. * view.phase_ms as f64 / day;
        if op == ServerTimeOp::Query {
            let freeze = if self.frozen { " (frozen)" } else { "" };
            return Ok((self.env.revision, format!("time is {current:.2}h{freeze}")));
        }
        let revision = self
            .env
            .revision
            .checked_add(1)
            .context("environment revision exhausted")?;
        let message = if let ServerTimeOp::Freeze(frozen) = op {
            self.frozen = frozen;
            if frozen {
                "time frozen".into()
            } else {
                "time resumed".into()
            }
        } else {
            let hours = match op {
                ServerTimeOp::Set(h) => f64::from(h),
                ServerTimeOp::Add(delta) => (current + f64::from(delta)).rem_euclid(24.),
                _ => unreachable!(),
            };
            self.env
                .env
                .set_time_of_day((hours / 24. * day).round() as u64);
            format!("time now {hours:.2}h")
        };
        self.env.revision = revision;
        Ok((revision, message))
    }

    pub(in crate::authority) fn adjust_weather(&mut self, id: &str) -> Result<u64> {
        let key = match id {
            "clear" => WEATHER_CLEAR,
            "rain" => WEATHER_RAIN,
            "thunder" => WEATHER_THUNDER,
            id => id,
        };
        let revision = self
            .env
            .revision
            .checked_add(1)
            .context("environment revision exhausted")?;
        self.env
            .env
            .set_weather(key, &self.weather)
            .map_err(|_| anyhow!("invalid weather"))?;
        self.env.revision = revision;
        Ok(revision)
    }
}
