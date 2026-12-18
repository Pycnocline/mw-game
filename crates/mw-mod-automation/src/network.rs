//! 六邻接管线，服务时长包括首末段。同距离选择由规则库确定。
//! 保持相同拓扑再忽略包量查询一次，区分运力受阻与断路。
use mw_pathfind::{search, Cell, Graph};
use mw_runtime::{sites::parse, Reader, Writer};
use std::collections::BTreeMap;

/// 路线约束与本次查询结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    /// 无路线要求。
    None,
    /// 节点缺失或不存在连接。
    Unreachable,
    /// 存在连接但路径上没有足够余量。
    Blocked,
    /// 当前可行的最短服务时间路线。
    Ready {
        /// 相对站点的管段坐标。
        path: Vec<Cell>,
        /// 各段服务时间之和。
        travel_ms: u64,
    },
}
#[derive(Clone, Default)]
pub struct Network {
    nodes: BTreeMap<Cell, (u32, u32)>,
    request: Option<(Cell, Cell, u32)>,
}
struct Map<'a>(&'a Network, bool);
impl Graph for Map<'_> {
    fn neighbors(&self, c: Cell, out: &mut Vec<Cell>) {
        for i in 0..3 {
            for d in [-1, 1] {
                if let Some(v) = c[i].checked_add(d) {
                    let mut p = c;
                    p[i] = v;
                    if self.0.nodes.contains_key(&p) {
                        out.push(p);
                    }
                }
            }
        }
    }
    fn service_ms(&self, c: Cell) -> Option<u32> {
        Some(self.0.nodes.get(&c)?.0)
    }
    fn packet(&self, c: Cell) -> u32 {
        if self.1 {
            u32::MAX
        } else {
            self.0.nodes.get(&c).map_or(0, |n| n.1)
        }
    }
}
fn cell(x: &str, y: &str, z: &str) -> Result<Cell, String> {
    Ok([parse(x)?, parse(y)?, parse(z)?])
}
pub(crate) fn read_cell(r: &mut Reader<'_>) -> Result<Cell, String> {
    Ok([r.i32()?, r.i32()?, r.i32()?])
}
pub(crate) fn write_cell(w: &mut Writer, c: Cell) {
    for n in c {
        w.i32(n);
    }
}

impl Network {
    pub fn edit(&mut self, op: &str, args: &[&str]) -> Result<(), String> {
        match (op, args) {
            ("node", [x, y, z, ms, n]) => {
                let t = parse(ms)?;
                if t == 0 {
                    return Err("服务时间必须大于零".into());
                }
                self.nodes.insert(cell(x, y, z)?, (t, parse(n)?));
            }
            ("cut", [x, y, z]) => {
                self.nodes
                    .remove(&cell(x, y, z)?)
                    .ok_or("要拆的管段不存在")?;
            }
            ("route", [x, y, z, a, b, c, n]) => {
                let n = parse(n)?;
                if n == 0 {
                    return Err("包量必须大于零".into());
                }
                self.request = Some((cell(x, y, z)?, cell(a, b, c)?, n));
            }
            ("clear", []) => self.request = None,
            _ => return Err("管线操作参数不匹配".into()),
        }
        Ok(())
    }
    pub fn query(&self) -> Route {
        let Some((from, to, n)) = self.request else {
            return Route::None;
        };
        let tree = search(&Map(self, false), from, n);
        if let Some(travel_ms) = tree.time(to) {
            return Route::Ready {
                path: tree.path(to).unwrap(),
                travel_ms,
            };
        }
        if search(&Map(self, true), from, n).time(to).is_some() {
            Route::Blocked
        } else {
            Route::Unreachable
        }
    }
    pub fn write(&self, w: &mut Writer) {
        w.u32(self.nodes.len() as u32);
        for (&p, &(ms, n)) in &self.nodes {
            write_cell(w, p);
            w.u32(ms).u32(n);
        }
        w.u8(self.request.is_some() as u8);
        if let Some((from, to, n)) = self.request {
            write_cell(w, from);
            write_cell(w, to);
            w.u32(n);
        }
    }
    pub fn read(r: &mut Reader<'_>) -> Result<Self, String> {
        let mut nodes = BTreeMap::new();
        for _ in 0..r.u32()? {
            let (p, t, n) = (read_cell(r)?, r.u32()?, r.u32()?);
            if t == 0 || nodes.insert(p, (t, n)).is_some() {
                return Err("管段重复或时长非法".into());
            }
        }
        let request = match r.u8()? {
            0 => None,
            1 => Some((read_cell(r)?, read_cell(r)?, r.u32()?)),
            _ => return Err("路线标志错误".into()),
        };
        if matches!(request, Some((_, _, 0))) {
            return Err("包量错误".into());
        }
        Ok(Self { nodes, request })
    }
}
