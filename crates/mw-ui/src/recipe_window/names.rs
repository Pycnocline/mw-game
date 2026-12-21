//! 加工方式和液体的名字、图标与颜色。

use mw_items::ItemRegistry;

use super::model::CRAFTING;
use crate::draw::Color;

/// 页签或标题里代表一种加工方式的物品。
pub(crate) fn station_item(reg: &ItemRegistry, station: &str) -> Option<mw_items::ItemId> {
    if station == CRAFTING {
        return reg.id("workbench");
    }
    // 少数配方站只写机种不写档位，取最低的那一档。
    reg.id(station)
        .or_else(|| (0..3).find_map(|t| reg.id(&format!("{station}_t{t}"))))
}

pub(crate) fn station_name(reg: &ItemRegistry, station: &str) -> String {
    if station == CRAFTING {
        return crate::i18n::tr("ui.lookup.crafting");
    }
    station_item(reg, station).map_or_else(
        || {
            // 没有对应物品的配方站单独给名字。
            let key = format!("ui.lookup.station.{station}");
            let name = crate::i18n::tr(&key);
            if name == key {
                station.to_owned()
            } else {
                name
            }
        },
        |id| crate::i18n::item_def_name(reg.get(id)),
    )
}

pub(crate) fn fluid_name(key: &str) -> String {
    let lang = format!("play.fluid.{key}");
    let name = crate::i18n::tr(&lang);
    if name == lang {
        key.to_owned()
    } else {
        name
    }
}

/// 没有图标的液体按标识配一个固定颜色。
pub(crate) fn fluid_color(key: &str) -> Color {
    let h = key.bytes().fold(2_166_136_261_u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(16_777_619)
    });
    let part = |shift: u32| 70 + ((h >> shift) % 140) as u8;
    Color(part(0), part(8), part(16), 255)
}
