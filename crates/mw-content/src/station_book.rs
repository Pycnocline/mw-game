//! 从内置机器数据整理出配方查询要用的资料：各配方站的机器等级与流体配方。

use mw_items::{FluidRecipe, StationBook};

use crate::content_shell::SHELL_CHEM_JSON;
use crate::data::Tier1;
use crate::{CHEM1_JSON, POWER_SHARD_JSON, SHELL_JSON, TIER1_JSON};

/// 内置数据随程序编译，解析失败说明数据本身坏了，由返回值告知调用方。
pub fn station_book() -> Result<StationBook, serde_json::Error> {
    let mut book = StationBook::default();
    for text in [
        TIER1_JSON,
        CHEM1_JSON,
        SHELL_JSON,
        SHELL_CHEM_JSON,
        POWER_SHARD_JSON,
    ] {
        let d: Tier1 = serde_json::from_str(text)?;
        for m in &d.machines {
            book.add_station(&m.station, m.tier);
            for extra in &m.also {
                book.add_station(extra, m.tier);
            }
        }
        for r in d.fluid_recipes {
            book.add_fluid(FluidRecipe {
                station: r.station,
                fluids_in: r.inputs,
                fluids_out: r.outputs,
                items_in: r.items,
                items_out: r.item_outputs,
                time_ms: r.time_ms,
                energy: r.energy,
            });
        }
    }
    Ok(book)
}

#[cfg(test)]
mod tests {
    #[test]
    fn builtin_data_yields_tiers_and_fluid_recipes() {
        let book = super::station_book().expect("内置数据应能解析");
        assert_eq!(book.tier("crusher"), Some(1));
        assert!(!book.fluids().is_empty());
    }
}
