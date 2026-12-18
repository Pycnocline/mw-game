//! 从有向线路和真实箱子余量构造只读查询图。站点仅持有绑定和上次读数。
use crate::{
    network::{read_cell, write_cell},
    Desk, Route,
};
use mw_pathfind::{search, Cell, Graph};
use mw_runtime::{Reader, Writer};
use std::collections::BTreeMap;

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
    packet: u32,
}

/// 某一种物品在此刻可用的有向运输线。
pub struct Lane {
    /// 起点箱。
    pub from: Cell,
    /// 终点箱。
    pub to: Cell,
    /// 所有管段的服务时长，毫秒。
    pub ms: u32,
    /// 同时满足入线和出线条件的最大包量。
    pub room: u32,
}

impl Desk {
    /// 当前站点的绑定。手工独立站点不请求物流数据。
    pub fn binding(&self) -> Option<&Binding> {
        self.live.as_ref()
    }

    /// 更新库存和路线。不存在的目标箱无法提供库存读数。
    pub fn observe(&mut self, stock: Option<u32>, lines: impl IntoIterator<Item = Lane>) -> bool {
        let Some(binding) = &self.live else {
            return false;
        };
        let rule = self.rules.get_mut(&binding.key).unwrap();
        let previous = rule.alert.stock;
        let route = if let Some(n) = stock {
            rule.observe(self.base, &binding.key, u64::from(n));
            binding.query(lines)
        } else {
            rule.alert.stock = None;
            Route::Unreachable
        };
        let changed = previous != rule.alert.stock || route != self.route;
        self.route = route;
        changed
    }
}

// 每个箱子和每条运输线独立编号，允许平行线和单向环路。
// 图的节点费用必须为正。把线路的 1ms 移给其目标箱，起点的 1ms 在读数中扣回。
#[derive(Default)]
struct Map {
    ids: BTreeMap<Cell, Cell>,
    cells: Vec<Cell>,
    links: BTreeMap<Cell, Vec<Cell>>,
    costs: Vec<(u32, u32)>,
}
impl Map {
    fn terminal(&mut self, p: Cell) -> Cell {
        *self.ids.entry(p).or_insert_with(|| {
            let n = self.cells.len() as i32;
            self.cells.push(p);
            [n, 0, 0]
        })
    }
}
impl Graph for Map {
    fn neighbors(&self, c: Cell, out: &mut Vec<Cell>) {
        if let Some(next) = self.links.get(&c) {
            out.extend_from_slice(next);
        }
    }
    fn service_ms(&self, c: Cell) -> Option<u32> {
        Some(if c[1] == 0 {
            1
        } else {
            self.costs[c[0] as usize].0 - 1
        })
    }
    fn packet(&self, c: Cell) -> u32 {
        if c[1] == 0 {
            u32::MAX
        } else {
            self.costs[c[0] as usize].1
        }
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
    fn query(&self, lines: impl IntoIterator<Item = Lane>) -> Route {
        let mut map = Map::default();
        let start = map.terminal(self.from);
        let end = map.terminal(self.to);
        for line in lines {
            if line.ms < 2 {
                continue;
            }
            let a = map.terminal(line.from);
            let b = map.terminal(line.to);
            let edge = [map.costs.len() as i32, 1, 0];
            map.costs.push((line.ms, line.room));
            map.links.entry(a).or_default().push(edge);
            map.links.insert(edge, vec![b]);
        }
        let tree = search(&map, start, self.packet);
        if let Some(ms) = tree.time(end) {
            let path = tree
                .path(end)
                .unwrap()
                .into_iter()
                .filter(|c| c[1] == 0)
                .map(|c| map.cells[c[0] as usize])
                .collect();
            return Route::Ready {
                path,
                travel_ms: ms - 1,
            };
        }
        map.costs.iter_mut().for_each(|c| c.1 = u32::MAX);
        if search(&map, start, self.packet).time(end).is_some() {
            Route::Blocked
        } else {
            Route::Unreachable
        }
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
