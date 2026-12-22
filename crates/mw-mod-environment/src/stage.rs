//! 暂存差量：时间与天气字段的绝对写入。

use mw_runtime::{Reader, Writer};
use mw_world::environment::Environment;

const F_SIM: u8 = 1;
const F_OFFSET: u8 = 2;
const F_WEATHER: u8 = 4;
const F_FROZEN: u8 = 8;
const F_HOLD: u8 = 16;
const MAX_ID_LEN: usize = 128;

/// “字段 := 值”的绝对写入，`None` 表示不写。
///
/// 编码：`u8 掩码`（1 模拟时钟、2 太阳偏移、4 天气、8 冻结、16 天气保持时刻），再按位序依次写
/// `u64 sim_ms`、`u64 solar_offset_ms`（补码）、`u32 长度 + UTF-8 天气标识`、`u8 冻结`、`u64 天气保持时刻`，小端。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EnvironmentStage {
    /// 模拟时钟（毫秒）。
    pub sim_ms: Option<u64>,
    /// 视觉太阳偏移（毫秒）。
    pub solar_offset_ms: Option<i64>,
    /// 天气标识。
    pub weather: Option<String>,
    /// 冻结标志。
    pub frozen: Option<bool>,
    /// 天气保持到的模拟时刻（毫秒）。
    pub weather_hold_until_ms: Option<u64>,
}

impl EnvironmentStage {
    /// 把差量叠到环境上。天气标识非法时忽略该字段，不会失败。
    pub(crate) fn overlay(&self, env: &Environment) -> Environment {
        let mut b = env.to_bytes();
        let id = self.weather.as_deref().map(str::as_bytes);
        if let Some(v) = self.sim_ms {
            b[16..24].copy_from_slice(&v.to_le_bytes());
        }
        if let Some(v) = self.solar_offset_ms {
            b[24..32].copy_from_slice(&v.to_le_bytes());
        }
        if let Some(v) = self.weather_hold_until_ms {
            b[32..40].copy_from_slice(&v.to_le_bytes());
        }
        if let Some(id) = id {
            let mut nb = b[..40].to_vec();
            nb.extend_from_slice(&(id.len() as u32).to_le_bytes());
            nb.extend_from_slice(id);
            b = nb;
        }
        Environment::from_bytes(&b).unwrap_or_else(|_| env.clone())
    }
}

impl mw_runtime::action::Stage for EnvironmentStage {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    fn encode(&self) -> Vec<u8> {
        let mut mask = 0;
        let mut w = Writer::new();
        w.u8(0);
        if let Some(v) = self.sim_ms {
            mask |= F_SIM;
            w.u64(v);
        }
        if let Some(v) = self.solar_offset_ms {
            mask |= F_OFFSET;
            w.u64(v as u64);
        }
        if let Some(v) = &self.weather {
            mask |= F_WEATHER;
            w.str(v);
        }
        if let Some(v) = self.frozen {
            mask |= F_FROZEN;
            w.u8(u8::from(v));
        }
        if let Some(v) = self.weather_hold_until_ms {
            mask |= F_HOLD;
            w.u64(v);
        }
        let mut out = w.finish();
        out[0] = mask;
        out
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        let mask = r.u8()?;
        if mask & !(F_SIM | F_OFFSET | F_WEATHER | F_FROZEN | F_HOLD) != 0 {
            return Err("环境差量含未知字段".into());
        }
        let mut s = Self::default();
        if mask & F_SIM != 0 {
            s.sim_ms = Some(r.u64()?);
        }
        if mask & F_OFFSET != 0 {
            s.solar_offset_ms = Some(r.u64()? as i64);
        }
        if mask & F_WEATHER != 0 {
            let id = r.str()?;
            if id.is_empty() || id.len() > MAX_ID_LEN {
                return Err("天气标识长度无效".into());
            }
            s.weather = Some(id.to_owned());
        }
        if mask & F_FROZEN != 0 {
            s.frozen = Some(match r.u8()? {
                0 => false,
                1 => true,
                _ => return Err("冻结标志无效".into()),
            });
        }
        if mask & F_HOLD != 0 {
            s.weather_hold_until_ms = Some(r.u64()?);
        }
        if !r.is_empty() {
            return Err("环境差量存在多余字节".into());
        }
        Ok(s)
    }
}
