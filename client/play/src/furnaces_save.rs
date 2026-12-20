//! 熔炉 v2。同 v1 的四个时钟、配方名和槽顺序，非空槽追加数据表。
use crate::container_codec::{len, slot, text, Reader};
use crate::furnaces::{Furnace, Furnaces, FURNACE_SLOTS};
use mw_items::ItemRegistry;
pub(crate) const VERSION: u8 = 2;

pub(crate) fn encode(furnaces: &Furnaces, items: &ItemRegistry) -> Result<Vec<u8>, String> {
    let mut out = vec![VERSION];
    out.extend(len(furnaces.entries().len())?);
    for (pos, shared) in furnaces.entries() {
        for v in [pos.x, pos.y, pos.z] {
            out.extend(v.to_le_bytes());
        }
        let f = shared
            .read()
            .map_err(|_| format!("furnaces {pos:?} 异常中断"))?;
        for t in [f.fuel_left_ms, f.fuel_max_ms, f.progress_ms, f.duration_ms] {
            out.extend(t.to_le_bytes());
        }
        text(&mut out, f.active_recipe.as_deref().unwrap_or(""), "配方名")
            .map_err(|e| format!("furnaces {pos:?}：{e}"))?;
        for i in 0..FURNACE_SLOTS {
            slot(&mut out, f.slot(i), items)
                .map_err(|e| format!("furnaces {pos:?} 槽 {i}：{e}"))?;
        }
    }
    Ok(out)
}

pub(crate) fn decode(
    bytes: &[u8],
    furnaces: &mut Furnaces,
    items: &ItemRegistry,
) -> Result<(), String> {
    let mut r = Reader(bytes);
    let v = r.take(1)?[0];
    if v != 1 && v != VERSION {
        return Err(format!("不支持的版本 {v}"));
    }
    for _ in 0..r.word()? {
        let pos = r.pos()?;
        if furnaces.entries().contains_key(&pos) {
            return Err(format!("重复位置 {pos:?}"));
        }
        let mut read = || -> Result<Furnace, String> {
            let mut f = Furnace {
                fuel_left_ms: r.time()?,
                fuel_max_ms: r.time()?,
                progress_ms: r.time()?,
                duration_ms: r.time()?,
                ..Default::default()
            };
            let name = r.text()?;
            f.active_recipe = (!name.is_empty()).then(|| name.to_owned());
            for i in 0..FURNACE_SLOTS {
                let stack = r.slot(items, v == 1).map_err(|e| format!("槽 {i}：{e}"))?;
                f.set_slot(i, stack, u32::MAX);
            }
            Ok(f)
        };
        furnaces.restore(pos, read().map_err(|e| format!("{pos:?}：{e}"))?);
    }
    r.finish()
}
