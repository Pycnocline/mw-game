//! 权限及回执由命令入口检查。时间与天气经环境域的 `Op` 核对并提交，绝对模拟时间不回拨。
use super::domain::{reject_text, run_env};
use super::Wildlife;
use crate::authority::srv_cmd::ServerTimeOp;
use anyhow::{anyhow, Result};
use mw_mod_environment::{EnvironmentRead, Op};
use mw_world::environment::{WEATHER_CLEAR, WEATHER_RAIN, WEATHER_THUNDER};

impl Wildlife {
    pub(in crate::authority) fn adjust_time(&mut self, op: ServerTimeOp) -> Result<(u64, String)> {
        let view = self.env.env().view(self.env.weather());
        let day = view.day_length_ms as f64;
        let current = 24. * view.phase_ms as f64 / day;
        if op == ServerTimeOp::Query {
            let freeze = if self.env.frozen() { " (frozen)" } else { "" };
            return Ok((self.sync.revision, format!("time is {current:.2}h{freeze}")));
        }
        let (domain_op, message) = if let ServerTimeOp::Freeze(frozen) = op {
            let text = if frozen {
                "time frozen"
            } else {
                "time resumed"
            };
            (Op::FreezeDaylight(frozen), text.to_owned())
        } else {
            let hours = match op {
                ServerTimeOp::Set(h) => f64::from(h),
                ServerTimeOp::Add(delta) => (current + f64::from(delta)).rem_euclid(24.),
                _ => unreachable!(),
            };
            let phase_ms = ((hours / 24. * day).round() as u64) % view.day_length_ms.max(1);
            (Op::SetTime { phase_ms }, format!("time now {hours:.2}h"))
        };
        run_env(&mut self.env, domain_op).map_err(|e| anyhow!(reject_text(e)))?;
        self.refresh_environment();
        Ok((self.sync.revision, message))
    }

    pub(in crate::authority) fn adjust_weather(&mut self, id: &str) -> Result<u64> {
        let key = match id {
            "clear" => WEATHER_CLEAR,
            "rain" => WEATHER_RAIN,
            "thunder" => WEATHER_THUNDER,
            id => id,
        };
        run_env(&mut self.env, Op::SetWeather(key.to_owned()))
            .map_err(|_| anyhow!("invalid weather"))?;
        self.refresh_environment();
        Ok(self.sync.revision)
    }
}
