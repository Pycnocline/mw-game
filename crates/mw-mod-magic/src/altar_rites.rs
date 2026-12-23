//! 祭台上的几种仪式：各自核对法阵、储量与供奉物，全部满足才一次扣除，失败不扣任何东西。

use crate::altar_field::{GROWTH_COST, GROWTH_OFFERING};
use crate::rite_altar::RiteAltar;
use mw_rites::magic_ritual_circles_1::{launch, CALM_MS, ECHO_COOLDOWN_MS, ECHO_PCT};

/// 生长仪式的标识。
const GROWTH: &str = "base:ritual_growth";
/// 安宁仪式的标识。
const CALM: &str = "base:ritual_calm";
/// 谐场回涌的标识。
const ECHO: &str = "base:ritual_field_echo";

// 成本、供奉物件数与安宁范围规则没有给出，以下都是暂定，待平衡。
/// 安宁仪式耗的储量。
const CALM_COST: u32 = 1_000;
/// 安宁仪式耗的药草束件数。
const CALM_OFFERING: u32 = 1;
/// 安宁范围是法阵半径的几倍；刷怪落点离玩家约 10 格，只算法阵里面等于没有。
const CALM_REACH: u32 = 8;
/// 谐场回涌耗的药草束件数。
const ECHO_OFFERING: u32 = 2;
/// 储量上限是评分的 100 倍、每秒回复评分点，所以回补上限的百分之几就是攒几秒。
const ECHO_CHARGE_MS: u64 = ECHO_PCT as u64 * 1_000;

impl RiteAltar {
    pub(crate) fn grow(&mut self) -> Result<Vec<u8>, String> {
        let mut field = self.field.clone();
        let radius = field.circle();
        field.start_growth(radius as i32)?;
        self.spend(GROWTH, GROWTH_COST, GROWTH_OFFERING.1)?;
        self.field = field;
        self.record(GROWTH)
    }

    pub(crate) fn calm(&mut self) -> Result<Vec<u8>, String> {
        if self.calm_left_ms > 0 {
            return Err("安宁还在生效".into());
        }
        self.spend(CALM, CALM_COST, CALM_OFFERING)?;
        self.calm_left_ms = CALM_MS;
        self.calm_radius = self.field.circle() * CALM_REACH;
        self.record(CALM)
    }

    pub(crate) fn echo(&mut self) -> Result<Vec<u8>, String> {
        if self.echo_wait_ms > 0 {
            let left = self.echo_wait_ms.div_ceil(60_000);
            return Err(format!("谐场回涌还要冷却 {left} 分钟"));
        }
        self.spend(ECHO, 0, ECHO_OFFERING)?;
        self.env.step(ECHO_CHARGE_MS);
        self.echo_wait_ms = ECHO_COOLDOWN_MS;
        self.record(ECHO)
    }

    fn spend(&mut self, ritual: &str, cost: u32, herbs: u32) -> Result<(), String> {
        let mut env = self.env.clone();
        let mut have = self.offerings.clone();
        let need = [(format!("base:{}", GROWTH_OFFERING.0), herbs)];
        launch(
            &mut env,
            self.field.circle(),
            ritual,
            cost,
            1,
            &mut have,
            &need,
        )
        .map_err(|e| e.to_string())?;
        have.retain(|_, n| *n > 0);
        (self.env, self.offerings) = (env, have);
        Ok(())
    }

    pub(crate) fn record(&mut self, ritual: &str) -> Result<Vec<u8>, String> {
        self.launched = self.launched.checked_add(1).ok_or("次数溢出")?;
        self.last = Some(ritual.to_owned());
        Ok(self.launched.to_le_bytes().to_vec())
    }
}
