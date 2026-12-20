//! 会话的世界时间、天气注册表与睡觉跳夜接线。
//!
//! 权威模拟时钟 `sim_ms` 来自 `LocalWorld::now_ms()`（整数毫秒）；
//! `/time set`、冻结视觉昼夜与睡觉仅调整 `solar_offset_ms`，绝不改动 `sim_ms`。

use crate::game::VoxelGame;
use crate::saving::Saving;
use mw_save::EnvironmentSave;
use mw_world::environment::{
    Environment, EnvironmentView, TimeOfDay, WeatherRegistry, DEFAULT_DAY_MS, WEATHER_CLEAR,
    WEATHER_RAIN, WEATHER_THUNDER,
};
use mw_world::BlockPos;

/// 会话持有的环境状态与天气注册表。
pub(crate) struct EnvState {
    pub env: Environment,
    pub weather: WeatherRegistry,
    pub frozen: bool,
}

impl EnvState {
    /// 打开或初始化环境状态；无存档时从默认晴朗早上（`07:12`）开始。
    pub fn open(saving: Option<&Saving>) -> Self {
        let weather = WeatherRegistry::new();
        let mut env = Environment::new(DEFAULT_DAY_MS).expect("默认昼夜长度有效");
        env.set_time_of_day(TimeOfDay::Day.phase_ms(DEFAULT_DAY_MS));
        if let Some(s) = saving {
            let mut save = EnvironmentSave(env);
            for problem in s.with_store(|store| mw_save::load_all(store, &mut [&mut save])) {
                eprintln!("存档里的环境状态读不出：{problem}");
            }
            env = save.0;
        }
        Self {
            env,
            weather,
            frozen: false,
        }
    }
}

impl VoxelGame {
    /// 每帧用权威整数毫秒时钟推进环境与天气；冻结时仅保持视觉昼夜相位不变。
    pub(crate) fn advance_environment(&mut self) {
        let sim_ms = self.dim.simulation.now_ms();
        let seed = self.admin.seed as u64;
        if self.env.frozen {
            let phase = self.env.env.phase_ms();
            self.env.env.advance_to(sim_ms, seed, &self.env.weather);
            self.env.env.set_time_of_day(phase);
        } else {
            self.env.env.advance_to(sim_ms, seed, &self.env.weather);
        }
    }

    /// 生成只读环境快照，供渲染、音效与界面消费。
    pub fn environment_view(&self) -> EnvironmentView {
        self.env.env.view(&self.env.weather)
    }

    /// 只读访问当前天气注册表。
    pub fn weather_registry(&self) -> &WeatherRegistry {
        &self.env.weather
    }

    /// 按昼夜预设设置视觉时刻；只改 `solar_offset_ms`，绝不改 `sim_ms`。
    pub fn set_time_of_day(&mut self, time: TimeOfDay) {
        if self.remote_life.is_some() {
            return;
        }
        let day_len = self.environment_view().day_length_ms;
        self.env.env.set_time_of_day(time.phase_ms(day_len));
    }

    /// 按毫秒相位设置视觉时刻；只改 `solar_offset_ms`，绝不改 `sim_ms`。
    pub fn set_time_phase_ms(&mut self, phase_ms: u64) {
        if self.remote_life.is_some() {
            return;
        }
        self.env.env.set_time_of_day(phase_ms);
    }

    /// 按 24 小时制设置视觉时刻（`0.0..24.0` 回绕）；只改 `solar_offset_ms`，绝不改 `sim_ms`。
    pub fn set_time_hours(&mut self, hours: f32) {
        if self.remote_life.is_some() {
            return;
        }
        let frac = (hours as f64 / 24.0).rem_euclid(1.0);
        let day_len = self.environment_view().day_length_ms as f64;
        self.env
            .env
            .set_time_of_day((frac * day_len).round() as u64);
    }

    /// 按小时增量拨动视觉时刻；只改 `solar_offset_ms`，绝不改 `sim_ms`。
    pub fn add_time_hours(&mut self, delta_hours: f32) {
        if self.remote_life.is_some() {
            return;
        }
        let view = self.environment_view();
        let current = (view.phase_ms as f64 / view.day_length_ms.max(1) as f64) * 24.0;
        self.set_time_hours((current + delta_hours as f64) as f32);
    }

    /// 冻结或恢复视觉昼夜流逝（权威 `sim_ms` 继续推进）。
    pub fn set_time_frozen(&mut self, frozen: bool) {
        if self.remote_life.is_some() {
            return;
        }
        self.env.frozen = frozen;
    }

    /// 当前视觉昼夜是否已冻结。
    pub fn time_frozen(&self) -> bool {
        self.env.frozen
    }

    /// 显式切换天气；支持短名 `clear`、`rain`、`thunder` 或完整 `namespace:path`。
    pub fn set_weather(&mut self, id: &str) -> Result<String, String> {
        if self.remote_life.is_some() {
            return Err("远程局由服务端设置天气".into());
        }
        let resolved = match id {
            "clear" => WEATHER_CLEAR,
            "rain" => WEATHER_RAIN,
            "thunder" => WEATHER_THUNDER,
            other => other,
        };
        self.env.env.set_weather(resolved, &self.env.weather)?;
        Ok(resolved.to_owned())
    }

    /// 尝试在床位 `bed_pos` 入睡至下一次日出：
    /// 仅在夜晚或当前天气允许入睡时成功，仅推进 `solar_offset_ms`（不改 `sim_ms`），
    /// 并将玩家重生点更新到床位上方。
    pub fn try_sleep_to_dawn(&mut self, bed_pos: BlockPos) -> Result<u64, &'static str> {
        if self.remote_life.is_some() {
            return Err("远程局由服务端处理睡眠");
        }
        let skipped = self.env.env.try_sleep_to_dawn(&self.env.weather)?;
        self.bind_bed_respawn(bed_pos);
        Ok(skipped)
    }
}
