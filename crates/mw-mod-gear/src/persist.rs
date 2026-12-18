//! 工具、背包和穿戴沿用各自规则库的存档格式。
use crate::{forge::Forge, rack::Rack};
use mw_gear::ToolState;
use mw_runtime::{Reader, Writer};
use mw_wear::{Expedition, WearState};
impl Rack {
    pub fn save(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.bytes(&self.expedition.encode());
        w.u64(self.forge.remaining.unwrap_or(0))
            .u64(self.forge.mined);
        w.bytes(
            &self
                .forge
                .tool
                .as_ref()
                .map(ToolState::to_bytes)
                .unwrap_or_default(),
        );
        let pool = self.forge.molten();
        w.u32(pool.len() as u32);
        for (k, n) in pool {
            w.str(&k).u32(n);
        }
        w.finish()
    }
    pub fn load(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        let expedition = Expedition::decode(r.bytes()?)?;
        let mut forge = Forge::new()?;
        let remaining = r.u64()?;
        forge.remaining = (remaining > 0).then_some(remaining);
        forge.mined = r.u64()?;
        let tool = r.bytes()?;
        if !tool.is_empty() {
            let state = ToolState::from_bytes(tool).ok_or("损坏的工具记录")?;
            let stats = state.parts.stats(forge.table).ok_or("无效材料")?;
            if state.wear > stats.durability || remaining > 0 && state.is_broken(stats.durability) {
                return Err("损坏的工具状态".into());
            }
            forge.tool = Some(state);
        } else if remaining > 0 {
            return Err("挖掘时缺少工具".into());
        }
        for _ in 0..r.u32()? {
            let key = r.str()?;
            let n = r.u32()?;
            if forge.table.get(key).is_none() || n == 0 || forge.pool.micro(key) != 0 {
                return Err("熔池记录无效".into());
            }
            forge.pool.add_micro(key, n);
        }
        if !r.is_empty() {
            return Err("多余的装备记录".into());
        }
        Ok(Self { forge, expedition })
    }
}
