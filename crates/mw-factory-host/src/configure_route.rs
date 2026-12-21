//! 调度节点的设置：解析、核对、落地与回显，单机与服务端共用同一份。
//!
//! 文本格式见 `mw_mod_factory::route_op`；物品键在这里解析成编号。核对（[`Industry::configurable`]）
//! 与落地（[`Industry::configure`]）用同一份解析，核对为真时落地不会被拒绝。

use crate::industry::Industry;
use mw_logistics::logistics_x_later::Disk;
use mw_mod_factory::{
    decode_program, encode_program, parse_route, route_keys, RouteAdd, RouteOp, PROGRAM_MAGIC,
    ROUTE_PREFIX,
};
use mw_mod_logistics::site::{Module, Plug, BASE_SLOTS, SLOT_KITS_MAX};
use mw_mod_logistics::site::{Pipes, WideNode};
use mw_world::BlockPos;

/// 解析后的调度节点设置，物品已是编号。
pub(crate) enum Route {
    Clear,
    Kits(usize),
    Add(Plug),
    Del(usize),
    Order(u32, u32),
    Program(WideNode),
}

impl Industry {
    fn resolve_opt(&self, key: Option<&str>) -> Result<Option<u32>, String> {
        key.map(|k| self.resolve(&[k]).map(|v| v[0])).transpose()
    }

    /// 解析 `route:` 设置；不是这类设置为 `None`。
    pub(crate) fn parse_route_config(&self, spec: &str) -> Option<Result<Route, String>> {
        if spec.starts_with(PROGRAM_MAGIC) {
            return Some(self.decode_node(spec.as_bytes()).map(Route::Program));
        }
        let op = parse_route(spec)?;
        Some(self.resolve_route(op))
    }

    // 先在空节点上按行试装。物品、档位、扩位或容量有一处无效，整盘拒绝。
    fn decode_node(&self, bytes: &[u8]) -> Result<WideNode, String> {
        let lines = decode_program(bytes).ok_or("程序盘格式错误")?;
        let mut node = WideNode::new(0);
        for line in lines.iter().skip(1) {
            let op = parse_route(line).ok_or("模块设置错误")?;
            match self.resolve_route(op)? {
                Route::Kits(k) => {
                    node = Pipes::route_with_kits(&node, k as u8).map_err(|_| "扩位件数量无效")?;
                }
                Route::Add(p) => node.insert(p).map_err(|_| "模块装不下或档位无效")?,
                _ => return Err("程序盘内容不合法".into()),
            }
        }
        Ok(node)
    }

    pub(crate) fn disk_program(&self, cell: BlockPos, source: Option<&[u8]>) -> Option<Vec<u8>> {
        if !self.pipes().is_route(cell) {
            return None;
        }
        let mut disk = Disk::default();
        if let Some(bytes) = source {
            self.decode_node(bytes).ok()?;
            let mut original = Disk::default();
            original.write(bytes.to_vec());
            original.copy_to(&mut disk);
        } else {
            let bytes = encode_program(&self.route_module_lines(cell));
            self.decode_node(&bytes).ok()?;
            disk.write(bytes);
        }
        disk.program().map(<[u8]>::to_vec)
    }

    fn resolve_route(&self, op: RouteOp<'_>) -> Result<Route, String> {
        // 存档名单长度用一个字节。盘中重复物品也要逐项计入。
        if matches!(&op, RouteOp::Add(RouteAdd::Supply(list, _) | RouteAdd::Extract(_, list)) if list.len() > usize::from(u8::MAX))
        {
            return Err("调度名单过长".into());
        }
        Ok(match op {
            RouteOp::Clear => Route::Clear,
            RouteOp::Kits(n) => Route::Kits(usize::from(n)),
            RouteOp::Del(i) => Route::Del(i),
            RouteOp::Order(k, n) => Route::Order(self.resolve(&[k])?[0], n),
            RouteOp::Add(a) => Route::Add(match a {
                RouteAdd::Receive(k, priority) => Plug::Core(Module::Receive {
                    item: self.resolve_opt(k)?,
                    priority,
                }),
                RouteAdd::Supply(list, reserve) => Plug::Core(Module::Supply {
                    whitelist: self.resolve(&list)?,
                    reserve,
                }),
                RouteAdd::Maintain(k, target) => Plug::Core(Module::Maintain {
                    item: self.resolve(&[k])?[0],
                    target,
                }),
                RouteAdd::Desk => Plug::Core(Module::Desk),
                RouteAdd::Extract(tier, list) => Plug::Extract {
                    tier,
                    whitelist: self.resolve(&list)?,
                },
                RouteAdd::Sweep => Plug::Sweep,
                RouteAdd::Terminus(capacity) => Plug::Terminus { capacity },
            }),
        })
    }

    /// 这格调度节点能否接受设置，与 [`Industry::configure_route`] 的拒绝条件一致。
    pub(crate) fn route_fits(&self, cell: BlockPos, op: &Route) -> bool {
        if !self.pipes().is_route(cell) {
            return false;
        }
        let plugs = || self.pipes().route_plugs(cell);
        match op {
            Route::Clear | Route::Program(_) => true,
            Route::Kits(n) => *n <= SLOT_KITS_MAX && plugs().len() <= BASE_SLOTS + n,
            Route::Add(p) => {
                plugs().len() < BASE_SLOTS + self.pipes().route_kits(cell)
                    && !matches!(p, Plug::Extract { tier, .. } if *tier > 2)
            }
            Route::Del(i) => *i < plugs().len(),
            Route::Order(item, n) => {
                *n > 0
                    && (*item as usize) < self.items().len()
                    && (self.pipes().is_route_desk(cell)
                        || plugs().contains(&Plug::Core(Module::Desk)))
            }
        }
    }

    /// 落地一条调度节点设置。
    pub(crate) fn configure_route(&mut self, cell: BlockPos, op: Route) -> Result<(), String> {
        match op {
            Route::Clear => self.pipes.route_clear(cell),
            Route::Program(node) => self.pipes.route_replace(cell, node),
            Route::Kits(n) => self.pipes.route_set_kits(cell, n),
            Route::Add(p) => self.pipes.route_add(cell, p),
            Route::Del(i) => self.pipes.route_remove(cell, i),
            Route::Order(item, n) => self.pipes.route_order(cell, item, n),
        }
        .map_err(|e| format!("{cell:?} 设置被拒绝：{e:?}"))
    }

    // 写盘只查目标节点，不查运行中的全网账本。
    fn route_module_lines(&self, cell: BlockPos) -> Vec<String> {
        let key = |i: u32| self.items().get(mw_items::ItemId(i)).key.clone();
        let keys = |l: &[u32]| route_keys(&l.iter().map(|&i| key(i)).collect::<Vec<_>>());
        let mut out = vec![format!(
            "{ROUTE_PREFIX}kits:{}",
            self.pipes().route_kits(cell)
        )];
        for p in self.pipes().route_plugs(cell) {
            out.push(match p {
                Plug::Core(Module::Receive { item, priority }) => format!(
                    "{ROUTE_PREFIX}add:receive:{}:{priority}",
                    item.map_or("*".to_owned(), key)
                ),
                Plug::Core(Module::Supply { whitelist, reserve }) => {
                    format!("{ROUTE_PREFIX}add:supply:{}:{reserve}", keys(&whitelist))
                }
                Plug::Core(Module::Maintain { item, target }) => {
                    format!("{ROUTE_PREFIX}add:maintain:{}:{target}", key(item))
                }
                Plug::Core(Module::Desk) => format!("{ROUTE_PREFIX}add:desk"),
                Plug::Extract { tier, whitelist } => {
                    format!("{ROUTE_PREFIX}add:extract:{tier}:{}", keys(&whitelist))
                }
                Plug::Sweep => format!("{ROUTE_PREFIX}add:sweep"),
                Plug::Terminus { capacity } => format!("{ROUTE_PREFIX}add:terminus:{capacity}"),
            });
        }
        out
    }

    /// 调度节点现有的设置，用同一套文本编码，窗口回显用。
    pub(crate) fn route_config_of(&self, cell: BlockPos) -> Vec<String> {
        let key = |i: u32| self.items().get(mw_items::ItemId(i)).key.clone();
        let mut out = self.route_module_lines(cell);
        out.extend(
            self.pipes()
                .route_orders(cell)
                .into_iter()
                .map(|(i, n)| format!("{ROUTE_PREFIX}order:{}:{n}", key(i))),
        );
        out
    }
}
