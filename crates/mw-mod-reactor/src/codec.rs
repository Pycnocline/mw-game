//! 按设备型号保存供料库存、能量和规则库的完整状态。
use super::{e, f, u, Device, Unit};
use e::Limit::*;
use mw_runtime::{Reader, Writer};
const LIMITS: [e::Limit; 6] = [None, Demand, PortCap, Coolant, WasteFull, NoFuel];

impl Device {
    pub fn save(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u64(self.energy);
        match &self.unit {
            Unit::Board(c) => w.str("fission").bytes(&c.encode()),
            Unit::Enriched {
                reactor,
                rate,
                load,
                limit,
            } => w
                .str("enriched")
                .bytes(&reactor.encode())
                .u64(*rate)
                .u64(*load)
                .u8(LIMITS.iter().position(|v| v == limit).unwrap() as u8),
            Unit::Ring {
                ring,
                turbine,
                supply,
                feed,
                plasma,
                produced,
            } => w
                .str("fusion")
                .bytes(&ring.encode())
                .bytes(&turbine.encode())
                .u64(*supply)
                .u64(feed[0])
                .u64(feed[1])
                .u64(*plasma)
                .u64(*produced),
        };
        w.finish()
    }
    pub fn load(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader::new(bytes);
        let energy = r.u64()?;
        let invalid = |_| "机组状态损坏";
        let unit = match r.str()? {
            "fission" => Unit::Board(Box::new(f::Core::decode(r.bytes()?).map_err(invalid)?)),
            "enriched" => Unit::Enriched {
                reactor: e::Reactor::decode(r.bytes()?).map_err(invalid)?,
                rate: r.u64()?,
                load: r.u64()?,
                limit: *LIMITS.get(r.u8()? as usize).ok_or("未知限制原因")?,
            },
            "fusion" => {
                let ring = u::Ring::decode(r.bytes()?).map_err(invalid)?;
                let turbine = u::Turbine::decode(r.bytes()?).map_err(invalid)?;
                let supply = r.u64()?;
                let feed = [r.u64()?, r.u64()?];
                let plasma = r.u64()?;
                let produced = r.u64()?;
                if plasma > produced {
                    return Err("产物数量错误".into());
                }
                Unit::Ring {
                    ring,
                    turbine,
                    supply,
                    feed,
                    plasma,
                    produced,
                }
            }
            _ => return Err("机组类型错误".into()),
        };
        if !r.is_empty() {
            return Err("机组数据未读完".into());
        }
        Ok(Self { energy, unit })
    }
}
