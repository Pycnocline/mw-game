//! 电网计量表的时段累计：最近 10 秒、1 分钟、10 分钟、1 小时经过的电量。
//!
//! 只有世界里有计量表时才工作。宿主在每个游戏整秒的最后一毫秒（`…999`）采样一次通过功率，
//! 记给这一整秒，所以结果与推进步长无关，整秒边界上开工、停工的负荷分毫不差；
//! 秒内的短暂波动按采样值计。累计窗口复用 `mw-gridstore` 的计量规则，随存档保存。

use mw_gridstore::{Meter, Window};
use mw_machine::{Factory, GridHealth, PowerClass};
use mw_world::{BlockPos, WorldEvent};
use std::collections::BTreeMap;
use std::sync::Mutex;

/// 计量表的域名；旧存档没有它，按没有累计读入。
pub const METERS: &str = "workshop_meters";
const VERSION: u8 = 1;
const HEALTH_MS: u64 = 250;
const WINDOWS: [Window; 4] = [Window::S10, Window::M1, Window::M10, Window::H1];

/// 计量表窗口里的读数。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MeterReadout {
    /// 当前通过功率（单位/秒）。
    pub power: u64,
    /// 最近 10 秒、1 分钟、10 分钟、1 小时经过的电量（单位）。
    pub totals: [u64; 4],
    /// 计量表所在电网此刻的供需，查看时现算。
    pub health: GridHealth,
}

/// 窗口编码里的受影响档位：0 为不缺电。
pub(crate) fn shed_class(code: u8) -> Result<Option<PowerClass>, String> {
    Ok(match code {
        0 => None,
        1 => Some(PowerClass::Protected),
        2 => Some(PowerClass::Normal),
        3 => Some(PowerClass::Background),
        _ => return Err("供电档位不对".into()),
    })
}

#[derive(Default)]
pub(crate) struct MeterLog {
    at: BTreeMap<BlockPos, Meter>,
    /// 最近一次现算的车间供需：窗口一帧要构建几次，大工厂不值得回回重算。
    health: Mutex<Option<(u64, BlockPos, GridHealth)>>,
}

impl MeterLog {
    /// 有没有要采样的计量表；没有时宿主不为它切片。
    pub(crate) fn is_active(&self, factory: &Factory) -> bool {
        !self.at.is_empty() || factory.cables.meter_positions().next().is_some()
    }

    /// 拆掉或换掉的计量表清空累计；区块卸载不算拆除。须在机器入账之后调用。
    pub(crate) fn apply(&mut self, factory: &Factory, events: &[WorldEvent]) {
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, old, new } if old != new => {
                    self.at.remove(&pos);
                }
                WorldEvent::ChunkLoaded(c) => self
                    .at
                    .retain(|&p, _| p.chunk() != c || factory.cables.is_meter_at(p)),
                _ => {}
            }
        }
    }

    /// 把此刻的通过功率记给当前这一游戏秒。
    pub(crate) fn sample(&mut self, factory: &Factory) {
        for pos in factory.cables.meter_positions() {
            self.at.entry(pos).or_default();
        }
        for (&pos, meter) in &mut self.at {
            meter.record(1000, factory.meter_power(pos).unwrap_or(0));
        }
    }

    /// `pos` 处的车间供需，每四分之一游戏秒最多重算一次。
    pub(crate) fn health(&self, factory: &Factory, now_ms: u64, pos: BlockPos) -> GridHealth {
        let slot = now_ms / HEALTH_MS;
        let mut cached = self.health.lock().unwrap_or_else(|e| e.into_inner());
        match *cached {
            Some((at, p, health)) if at == slot && p == pos => health,
            _ => {
                let health = factory.grid_health(pos).unwrap_or_default();
                *cached = Some((slot, pos, health));
                health
            }
        }
    }

    /// `pos` 处的时段累计，还没采过样为全零。
    pub(crate) fn totals(&self, pos: BlockPos) -> [u64; 4] {
        self.at
            .get(&pos)
            .map_or([0; 4], |m| WINDOWS.map(|w| m.stat.total_units(w)))
    }

    fn save(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        out.extend((self.at.len() as u32).to_le_bytes());
        for (p, meter) in &self.at {
            for v in [p.x, p.y, p.z] {
                out.extend(v.to_le_bytes());
            }
            let bytes = meter.encode();
            out.extend((bytes.len() as u32).to_le_bytes());
            out.extend(bytes);
        }
        out
    }

    /// 读回；格式不对时保持原状并返回原因。
    fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        fn take<'a>(rest: &mut &'a [u8], n: usize) -> Result<&'a [u8], String> {
            let (head, tail) = rest.split_at_checked(n).ok_or("计量记录被截断")?;
            *rest = tail;
            Ok(head)
        }
        fn word(rest: &mut &[u8]) -> Result<[u8; 4], String> {
            take(rest, 4)?.try_into().map_err(|_| "长度".into())
        }
        let mut rest = bytes;
        if take(&mut rest, 1)? != [VERSION] {
            return Err("不支持的计量记录版本".into());
        }
        let mut at = BTreeMap::new();
        for _ in 0..u32::from_le_bytes(word(&mut rest)?) {
            let mut p = [0; 3];
            for v in &mut p {
                *v = i32::from_le_bytes(word(&mut rest)?);
            }
            let len = u32::from_le_bytes(word(&mut rest)?) as usize;
            let meter = Meter::decode(take(&mut rest, len)?).map_err(|e| format!("{e:?}"))?;
            at.insert(BlockPos::new(p[0], p[1], p[2]), meter);
        }
        if !rest.is_empty() {
            return Err("计量记录有多余数据".into());
        }
        self.at = at;
        Ok(())
    }
}

impl crate::FactoryState {
    pub(crate) fn load_meters(&mut self, store: &mut dyn mw_save::StateStore) {
        match store.read_state(METERS) {
            Ok(Some(bytes)) => {
                if let Err(e) = self.meter_log.load(&bytes) {
                    eprintln!("存档里的计量记录读不出，已跳过：{e}");
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("存档里的计量记录读取失败，已跳过：{e}"),
        }
    }

    pub(crate) fn save_meters(
        &self,
        store: &mut dyn mw_save::StateStore,
        failed: &mut Vec<String>,
    ) {
        if let Err(e) = store.write_state(METERS, &self.meter_log.save()) {
            failed.push(format!("{METERS}：{e}"));
        }
    }
}
