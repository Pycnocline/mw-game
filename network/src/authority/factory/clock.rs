//! 工厂自己的时钟：与工厂域同批存档，重启从它起算，而不是从世界时钟起算。
//!
//! 崩溃重放会把工厂推进到崩溃前的时间，可能领先重启后的世界时钟；存下这个时钟，
//! 现场运行与重放就遵守同一条规则（见 `docs/design/foundation/tick-input-log.md` 第 5 节）。

use anyhow::{anyhow, Result};
use mw_save::StateStore;

/// 工厂时钟的存档域名。
pub(in crate::authority) const FACTORY_CLOCK_STATE: &str = "authority-factory-clock";

/// 读存档里的工厂时钟（游戏毫秒）：没有（旧存档）为 `None`，长度不对拒绝开服。
pub(super) fn load(store: &mut dyn StateStore) -> Result<Option<u64>> {
    match store.read_state(FACTORY_CLOCK_STATE)? {
        Some(bytes) => Ok(Some(u64::from_le_bytes(
            bytes
                .as_slice()
                .try_into()
                .map_err(|_| anyhow!("{FACTORY_CLOCK_STATE} 存档域长度不是 8 字节"))?,
        ))),
        None => Ok(None),
    }
}

/// 把工厂时钟写进当前批次。
pub(super) fn save(ms: u64, store: &mut dyn StateStore) -> Result<()> {
    store.write_state(FACTORY_CLOCK_STATE, &ms.to_le_bytes())?;
    Ok(())
}
