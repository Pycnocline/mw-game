//! 被所属时代的新配方顶替的旧配方：先从目录里撤下旧的，再接上新的。

use mw_items::{Catalog, DataError};

mod generator;
mod hauling;
mod vault_silicon;

/// 逐组替换。缺新材料的组保持原样，所以只装部分内容时仍做得出来。
pub(super) fn apply(
    catalog: &mut Catalog,
    exists: &impl Fn(&str) -> bool,
) -> Result<(), DataError> {
    vault_silicon::press_from_boules(catalog, exists)?;
    generator::wait_for_brass(catalog, exists)?;
    hauling::wait_for_brass(catalog, exists)
}
