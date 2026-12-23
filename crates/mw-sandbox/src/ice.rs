//! 普通冰之外的两种冰：浮冰压得密实、发白，蓝冰更密、颜色最深。
//!
//! 普通冰 `base:ice` 在地表装饰里登记。三种只差颜色、浑浊和坚硬程度，都一样滑、一样透光。

use mw_world::Registry;

use crate::construction::solid;

pub(crate) fn register(reg: &mut Registry) -> Result<(), String> {
    for (name, break_ms) in [("base:pack_ice", 500), ("base:blue_ice", 900)] {
        let mut def = solid(reg, name, None)?;
        (def.opaque, def.translucent, def.break_ms) = (false, true, break_ms);
        reg.register(def)?;
    }
    Ok(())
}
