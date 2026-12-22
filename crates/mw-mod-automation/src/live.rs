//! 调度台与真实物流的绑定。站点仅持有绑定和上次读数，运输图由全部调度台共用。
use crate::{
    network::{read_cell, write_cell},
    Desk, Lanes, Route,
};
use mw_pathfind::Cell;
use mw_runtime::{Reader, Writer};

/// 一条库存监听对应的真实物品及端点。
#[derive(Clone)]
pub struct Binding {
    /// 规则中的稳定名称。
    pub key: String,
    /// 物流物品编号。
    pub item: u32,
    /// 实际源箱坐标。
    pub from: Cell,
    /// 目标箱坐标。观测的是该箱中已入库的数量。
    pub to: Cell,
    pub(crate) packet: u32,
}

impl Desk {
    /// 当前站点的绑定。手工独立站点不请求物流数据。
    pub fn binding(&self) -> Option<&Binding> {
        self.live.as_ref()
    }

    /// 更新库存和路线。不存在的目标箱无法提供库存读数。`lanes` 应已换成当前的线路，
    /// `room` 按线路下标给出绑定物品此刻能放进的数量，要同时满足入线和出线条件。
    pub fn observe(
        &mut self,
        stock: Option<u32>,
        lanes: &mut Lanes,
        room: impl Fn(usize) -> u32,
    ) -> bool {
        let Some(binding) = &self.live else {
            return false;
        };
        let rule = self.rules.get_mut(&binding.key).unwrap();
        let previous = rule.alert.stock;
        let route = if let Some(n) = stock {
            rule.observe(self.base, &binding.key, u64::from(n));
            lanes.route(binding, room)
        } else {
            rule.alert.stock = None;
            &Route::Unreachable
        };
        let moved = *route != self.route;
        if moved {
            self.route = route.clone();
        }
        moved || previous != rule.alert.stock
    }
}

impl Binding {
    pub(super) fn new(
        key: &str,
        item: u32,
        from: Cell,
        to: Cell,
        packet: u32,
    ) -> Result<Self, String> {
        if from == to || packet == 0 {
            return Err("线路端点或包量错误".into());
        }
        Ok(Self {
            key: key.into(),
            item,
            from,
            to,
            packet,
        })
    }
    pub(super) fn write(&self, w: &mut Writer, route: &Route) {
        w.u8(1).str(&self.key).u32(self.item).u32(self.packet);
        write_cell(w, self.from);
        write_cell(w, self.to);
        match route {
            Route::Ready { path, travel_ms } => {
                w.u8(2).u64(*travel_ms).u32(path.len() as u32);
                for &p in path {
                    write_cell(w, p);
                }
            }
            Route::Blocked => {
                w.u8(1);
            }
            _ => {
                w.u8(0);
            }
        }
    }
    pub(super) fn read(r: &mut Reader<'_>) -> Result<(Self, Route), String> {
        if r.u8()? != 1 {
            return Err("未知绑定版本".into());
        }
        let (key, item, packet) = (r.str()?, r.u32()?, r.u32()?);
        let binding = Self::new(key, item, read_cell(r)?, read_cell(r)?, packet)?;
        let route = match r.u8()? {
            0 => Route::Unreachable,
            1 => Route::Blocked,
            2 => {
                let travel_ms = r.u64()?;
                let path = (0..r.u32()?)
                    .map(|_| read_cell(r))
                    .collect::<Result<Vec<_>, _>>()?;
                if travel_ms == 0
                    || path.first() != Some(&binding.from)
                    || path.last() != Some(&binding.to)
                {
                    return Err("无效的已观测路径".into());
                }
                Route::Ready { path, travel_ms }
            }
            _ => return Err("未知线路状态".into()),
        };
        Ok((binding, route))
    }
}
