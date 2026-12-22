//! 会话的世界时间、天气注册表与睡觉跳夜接线。
//!
//! 环境状态由 `mw-mod-environment` 的 [`EnvironmentState`] 独占：每帧推进、`/time`、冻结昼夜、
//! `/weather` 与睡觉跳夜都经 [`Op`] 走核对与提交。权威模拟时钟 `sim_ms` 来自
//! `LocalWorld::now_ms()`（整数毫秒）；设时、冻结与跳夜只改 `solar_offset_ms`，绝不改动 `sim_ms`。
//! 单机 `environment` 存档与域载荷逐字节相同，冻结标志不入档。
//!
//! 全部维度共用这一个环境（`dimensions.md` 第 3 节允许各维度各持一份，单机暂不拆）。
//! `env` 是只读镜像：每次提交后从域状态刷新，读取路径与远程局（远端直接写镜像）共用它。

use crate::game::VoxelGame;
use crate::saving::Saving;
use mw_mod_environment::{
    commit, EnvironmentDomain, EnvironmentRead, EnvironmentStage, EnvironmentState, Intent, Op,
};
use mw_runtime::{Domain, Reject};
use mw_save::EnvironmentSave;
use mw_world::environment::{
    Environment, EnvironmentView, TimeOfDay, WeatherRegistry, DEFAULT_DAY_MS, WEATHER_CLEAR,
    WEATHER_RAIN, WEATHER_THUNDER,
};
use mw_world::BlockPos;

/// 会话持有的环境状态与天气注册表。
pub(crate) struct EnvState {
    state: EnvironmentState,
    /// 域状态的只读镜像，远程局由远端消息直接覆盖。
    pub env: Environment,
    pub weather: WeatherRegistry,
}

impl EnvState {
    /// 打开或初始化环境状态；无存档时从默认晴朗早上（`07:12`）开始。
    pub fn open(saving: Option<&Saving>) -> Self {
        Self::open_seeded(saving, 0)
    }

    /// 同 [`Self::open`]，并给天气窗口抽取用的世界种子。
    pub fn open_seeded(saving: Option<&Saving>, seed: u64) -> Self {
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
            state: EnvironmentState::new(env.clone(), weather.clone(), seed),
            env,
            weather,
        }
    }

    /// 执行一个环境操作，成功后刷新镜像。被拒绝时状态不变。
    fn run_op(&mut self, op: Op) -> Result<(), Reject> {
        let intent = Intent {
            op,
            expect_rev: None,
        };
        let checked = EnvironmentDomain::check(&self.state, &intent)?;
        let mut stage = EnvironmentStage::default();
        EnvironmentDomain::apply(&self.state, &mut stage, &checked.plan)?;
        commit(&mut self.state, &stage);
        self.env = self.state.env().clone();
        Ok(())
    }

    /// 同 [`Self::run_op`]，拒绝原因转成给玩家看的文字。
    fn run(&mut self, op: Op) -> Result<(), String> {
        self.run_op(op).map_err(|e| match e {
            Reject::Invalid(why) => why.to_owned(),
            other => other.to_string(),
        })
    }

    /// 供跨域编排（睡觉跳夜）直接核对与提交的域状态；改完须调 [`Self::refresh`]。
    pub(crate) fn domain_mut(&mut self) -> &mut EnvironmentState {
        &mut self.state
    }

    /// 从域状态刷新只读镜像。
    pub(crate) fn refresh(&mut self) {
        self.env = self.state.env().clone();
    }

    /// 权威环境的存档包装。
    pub fn save(&self) -> EnvironmentSave {
        EnvironmentSave(self.state.env().clone())
    }

    /// 天气与铺雪用的世界种子。
    pub(crate) fn seed(&self) -> u64 {
        EnvironmentRead::seed(&self.state)
    }

    pub fn frozen(&self) -> bool {
        self.state.frozen()
    }

    /// 推进到权威毫秒；早于已有时刻的不动。
    pub fn advance(&mut self, sim_ms: u64) {
        if sim_ms > self.state.env().sim_ms() {
            let _ = self.run(Op::Advance { until_ms: sim_ms });
        }
    }

    fn day_length_ms(&self) -> u64 {
        self.state.env().view(&self.weather).day_length_ms.max(1)
    }

    fn set_phase(&mut self, phase_ms: u64) {
        let phase_ms = phase_ms % self.day_length_ms();
        let _ = self.run(Op::SetTime { phase_ms });
    }
}

impl VoxelGame {
    /// 每帧用权威整数毫秒时钟推进环境与天气；冻结时仅保持视觉昼夜相位不变。
    pub(crate) fn advance_environment(&mut self) {
        let sim_ms = self.dim.simulation.now_ms();
        let before = self.env.env.sim_ms();
        self.env.advance(sim_ms);
        self.settle_snow(before);
    }

    /// 生成只读环境快照，供渲染、音效与界面消费。外域没有雨雪雷。
    pub fn environment_view(&self) -> EnvironmentView {
        let mut view = self.env.env.view(&self.env.weather);
        if !self.active_dimension().is_main() {
            view.weather = mw_world::environment::WEATHER_CLEAR.into();
            view.sky_light_penalty = 0;
            (view.precipitation, view.wetness, view.thunder) = (0, 0, false);
        }
        view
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
        self.env.set_phase(time.phase_ms(day_len));
    }

    /// 按毫秒相位设置视觉时刻；只改 `solar_offset_ms`，绝不改 `sim_ms`。
    pub fn set_time_phase_ms(&mut self, phase_ms: u64) {
        if self.remote_life.is_some() {
            return;
        }
        self.env.set_phase(phase_ms);
    }

    /// 按 24 小时制设置视觉时刻（`0.0..24.0` 回绕）；只改 `solar_offset_ms`，绝不改 `sim_ms`。
    pub fn set_time_hours(&mut self, hours: f32) {
        if self.remote_life.is_some() {
            return;
        }
        let frac = (hours as f64 / 24.0).rem_euclid(1.0);
        let day_len = self.environment_view().day_length_ms as f64;
        self.env.set_phase((frac * day_len).round() as u64);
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
        let _ = self.env.run(Op::FreezeDaylight(frozen));
    }

    /// 当前视觉昼夜是否已冻结。
    pub fn time_frozen(&self) -> bool {
        self.env.frozen()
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
        self.env.run(Op::SetWeather(resolved.to_owned()))?;
        Ok(resolved.to_owned())
    }

    /// 尝试在床位 `bed_pos` 入睡至下一次日出：
    /// 仅在夜晚或当前天气允许入睡时成功，仅推进 `solar_offset_ms`（不改 `sim_ms`），
    /// 并将玩家重生点更新到床位上方。
    pub fn try_sleep_to_dawn(&mut self, bed_pos: BlockPos) -> Result<u64, &'static str> {
        if self.remote_life.is_some() {
            return Err("远程局由服务端处理睡眠");
        }
        let before = self.env.state.env().solar_offset_ms();
        self.env.run_op(Op::SkipNight).map_err(|e| match e {
            Reject::Invalid(why) => why,
            _ => "无法入睡",
        })?;
        let skipped = self.env.state.env().solar_offset_ms().wrapping_sub(before) as u64;
        self.bind_bed_respawn(bed_pos);
        Ok(skipped)
    }
}
