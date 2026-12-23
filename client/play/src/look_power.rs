//! 发电机与储能柜的准星信息行：出力、油箱、电量与充放电趋势。

use crate::game::VoxelGame;
use crate::look_extra::LookLine;
use crate::look_remote::Content;
use mw_factory_host::StorageCard;
use mw_world::BlockPos;

/// 毫单位换成整单位。
fn units(milli: u64) -> String {
    (milli / 1000).to_string()
}

impl VoxelGame {
    /// 准星指着发电机或储能柜时的摘要行；其他方块和工厂未启用时返回空列表。
    pub(crate) fn factory_power_lines(&self, pos: BlockPos) -> Vec<LookLine> {
        if let Some(Content::Storage(s)) = self.looked_content(pos) {
            return storage_lines(*s);
        }
        let Some(factory) = self.dim.simulation.state().factory.as_ref() else {
            return Vec::new();
        };
        let industry = &factory.industry;
        if let Some(g) = industry.generator_status(pos) {
            let (out, max) = (g.output.to_string(), g.max_output.to_string());
            let mut rows = vec![LookLine::brief(crate::i18n::tr_args(
                "play.power.output",
                &[("out", &out), ("max", &max)],
            ))];
            if !g.free {
                rows.push(LookLine::detail(crate::i18n::tr_args(
                    "play.power.fuel",
                    &[("fuel", &units(g.fuel)), ("cap", &units(g.fuel_cap))],
                )));
            }
            return rows;
        }
        factory
            .storage_card(pos)
            .map_or_else(Vec::new, storage_lines)
    }
}

/// 储能柜的电量与充放电两行。
fn storage_lines(s: StorageCard) -> Vec<LookLine> {
    let pct = (s.stored.saturating_mul(100) / s.capacity.max(1)).to_string();
    let (into, out) = (s.charge_rate.to_string(), s.discharge_rate.to_string());
    vec![
        LookLine::brief(crate::i18n::tr_args(
            "play.power.stored",
            &[
                ("stored", &units(s.stored)),
                ("cap", &units(s.capacity)),
                ("pct", &pct),
            ],
        )),
        LookLine::detail(crate::i18n::tr_args(
            "play.power.flow",
            &[("in", &into), ("out", &out)],
        )),
    ]
}
