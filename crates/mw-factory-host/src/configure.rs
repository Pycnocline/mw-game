//! 设置管件：入口过滤与分拣名单，单机与服务端共用 [`Industry::configure`]。
//!
//! 设置文本是带类型前缀的一行（见 `mw_mod_factory::op`）：`filter:<键,键>` 设这一格所在线的
//! 入口白名单，`list:<出口序号>:<键,键>` 设分拣管一个出口的白名单。新的管件设置在
//! [`Parsed`] 里加一个分支，核对（[`Industry::configurable`]）与落地（[`Industry::configure`]）
//! 共用同一个解析，窗口读回用 [`Industry::config_of`]。

use crate::configure_route::Route;
use crate::controllers::Control;
use crate::industry::Industry;
use crate::inline_host::InlineEdit;
use crate::rules::select_rule;
use mw_filter::SCRIPT_PREFIX;
use mw_mod_factory::{
    parse_cover, parse_faces, parse_filter, parse_inline, parse_limit, parse_list, parse_node,
    parse_rule,
};
use mw_mod_logistics::site::{CoverCfg, Covers, ENTRY_SLOT};
use mw_world::BlockPos;

/// 解析后的设置。
enum Parsed {
    /// 入口过滤，物品是登记键。
    Filter(Vec<u32>),
    /// 分拣名单：出口序号与物品。
    List(u8, Vec<u32>),
    /// 规则卡片：名单位置、原文与判定出的物品。
    Rule(u8, String, Vec<u32>),
    /// 限量管的每种物品上限。
    Limit(u32),
    /// 传输节点的提速件数。
    Node(u8),
    /// 调度节点的模块、扩位件、下单。
    Route(Route),
    /// 机器面件：面序号与要贴的件（`None` 为取下）。
    Cover(u8, Option<CoverCfg>),
    /// 直插方块的一项设置。
    Inline(InlineEdit),
    /// 工厂控制器的程序或起名。
    Control(Control),
    /// 机器六个面的进出打包值。
    Faces(u16),
}

impl Industry {
    pub(crate) fn resolve(&self, keys: &[&str]) -> Result<Vec<u32>, String> {
        keys.iter()
            .map(|n| {
                let key = n.strip_prefix("base:").unwrap_or(n);
                self.items()
                    .id(key)
                    .map(|i| i.0)
                    .ok_or_else(|| format!("未知物品 {n}"))
            })
            .collect()
    }

    fn parse_config(&self, spec: &str) -> Result<Parsed, String> {
        if let Some(faces) = parse_faces(spec) {
            return Ok(Parsed::Faces(faces));
        }
        if let Some(route) = self.parse_route_config(spec) {
            return route.map(Parsed::Route);
        }
        if let Some(control) = Control::parse(spec) {
            return control.map(Parsed::Control);
        }
        if let Some(keys) = parse_filter(spec) {
            return Ok(Parsed::Filter(self.resolve(&keys)?));
        }
        if let Some((exit, keys)) = parse_list(spec) {
            return Ok(Parsed::List(exit, self.resolve(&keys)?));
        }
        if let Some((exit, text)) = parse_rule(spec) {
            let slot = exit.unwrap_or(ENTRY_SLOT);
            return Ok(Parsed::Rule(
                slot,
                text.to_owned(),
                select_rule(self.items(), text)?,
            ));
        }
        if let Some(cap) = parse_limit(spec) {
            return Ok(Parsed::Limit(cap));
        }
        if let Some(kits) = parse_node(spec) {
            return Ok(Parsed::Node(kits));
        }
        if let Some(c) = parse_cover(spec) {
            let cfg = c.want.map(|w| self.cover_cfg(w)).transpose()?;
            return Ok(Parsed::Cover(c.face, cfg));
        }
        if let Some(want) = parse_inline(spec) {
            return Ok(Parsed::Inline(self.inline_edit(want)?));
        }
        Err(format!("不认识的设置 {spec}"))
    }

    /// 这格管件能否接受设置 `spec`，不改任何状态；拒绝条件与 `set_filter`、`set_list` 一致。
    pub fn configurable(&self, cell: BlockPos, spec: &str) -> bool {
        let fits = |ids: &[u32]| ids.len() <= self.pipes.filter_max(cell);
        match self.parse_config(spec) {
            Ok(Parsed::Filter(ids)) => self.pipes.has_cell(cell) && fits(&ids),
            Ok(Parsed::List(exit, ids)) => {
                self.pipes.has_cell(cell)
                    && exit < mw_mod_logistics::site::MAX_EXITS
                    && ids.len() <= mw_mod_logistics::site::MAX_ITEMS
            }
            Ok(Parsed::Rule(slot, text, ids)) if self.inline.has(cell) => {
                slot == ENTRY_SLOT
                    && !text.starts_with(SCRIPT_PREFIX)
                    && self.inline_fits(cell, &InlineEdit::Rule(text, ids))
            }
            Ok(Parsed::Rule(slot, ..)) => {
                self.pipes.has_cell(cell)
                    && (slot == ENTRY_SLOT || slot < mw_mod_logistics::site::MAX_EXITS)
            }
            Ok(Parsed::Limit(_)) => self.pipes.is_limiter(cell),
            Ok(Parsed::Node(kits)) => {
                self.pipes.is_node(cell) && kits <= mw_mod_logistics::site::MAX_KITS
            }
            Ok(Parsed::Route(op)) => self.route_fits(cell, &op),
            Ok(Parsed::Cover(face, cfg)) => match cfg {
                Some(cfg) => Covers::check(face, &cfg).is_ok(),
                None => face < mw_mod_logistics::site::FACES,
            },
            Ok(Parsed::Inline(edit)) => self.inline_fits(cell, &edit),
            Ok(Parsed::Control(_)) => self.controllers.has(cell),
            Ok(Parsed::Faces(_)) => self.read_machine(cell, |_| ()).is_some(),
            Err(_) => false,
        }
    }

    /// 给一格管件设置 `spec`。核对与落地用同一份解析，单机与服务端共用。
    pub fn configure(&mut self, cell: BlockPos, spec: &str) -> Result<(), String> {
        match self.parse_config(spec)? {
            Parsed::Filter(ids) => self.pipes.set_filter(cell, &ids),
            Parsed::List(exit, ids) => self.pipes.set_list(cell, exit, &ids),
            Parsed::Rule(ENTRY_SLOT, text, _)
                if self.inline.has(cell) && text.starts_with(SCRIPT_PREFIX) =>
            {
                return Err("直插件只支持卡片规则".into());
            }
            Parsed::Rule(ENTRY_SLOT, text, ids) if self.inline.has(cell) => {
                return self.configure_inline(cell, InlineEdit::Rule(text, ids));
            }
            Parsed::Rule(slot, text, ids) => self.pipes.set_rule(cell, slot, &text, &ids),
            Parsed::Limit(cap) => self.pipes.set_limit(cell, cap),
            Parsed::Node(kits) => self.pipes.set_node_kits(cell, kits),
            Parsed::Route(op) => return self.configure_route(cell, op),
            Parsed::Inline(edit) => return self.configure_inline(cell, edit),
            Parsed::Control(control) => return self.configure_control(cell, control),
            Parsed::Faces(faces) => {
                return self
                    .with_machine(cell, |m| m.set_faces(faces))
                    .ok_or_else(|| format!("{cell:?} 处没有机器"));
            }
            Parsed::Cover(face, Some(cfg)) => {
                return self
                    .covers
                    .set(cell, face, cfg)
                    .map_err(|e| format!("{cell:?} 设置被拒绝：{e:?}"));
            }
            Parsed::Cover(face, None) => {
                self.covers.remove(cell, face);
                return Ok(());
            }
        }
        .map_err(|e| format!("{cell:?} 设置被拒绝：{e:?}"))
    }

    /// 一格管件上现有的设置，用 [`Industry::configure`] 的文本编码，窗口用它回显。
    /// 入口过滤总在第一行；分拣名单每个设过的出口一行，按出口序号排序。
    pub fn config_of(&self, cell: BlockPos) -> Vec<String> {
        let keys = |ids: &[u32]| -> Vec<String> {
            let items = self.items();
            ids.iter()
                .map(|&i| items.get(mw_items::ItemId(i)).key.clone())
                .collect()
        };
        if self.controllers.has(cell) {
            return self.control_config_of(cell);
        }
        if self.inline.has(cell) {
            return self.inline_config_of(cell);
        }
        if self.pipes().is_route(cell) {
            return self.route_config_of(cell);
        }
        // 按规则设的名单可能有几千项，回显规则原文，不展开。
        let entry_rule = self.pipes.rule_at(cell, ENTRY_SLOT);
        let entry = if entry_rule.is_some() {
            &[]
        } else {
            self.pipes.filter_at(cell)
        };
        let mut out = vec![format!(
            "{}{}",
            mw_mod_factory::FILTER_PREFIX,
            keys(entry).join(",")
        )];
        if let Some(text) = entry_rule {
            out.push(mw_mod_factory::rule_item(None, text));
        }
        if self.pipes.is_limiter(cell) {
            out.push(mw_mod_factory::limit_item(
                self.pipes.limit_at(cell).unwrap_or(0),
            ));
        }
        if self.pipes.is_node(cell) {
            out.push(mw_mod_factory::node_item(self.pipes.node_kits(cell)));
        }
        for (face, c) in self.covers.at(cell) {
            out.push(self.cover_text(face, c));
        }
        for (_, exit, ids) in self.pipes.lists().filter(|r| r.0 == cell) {
            if let Some(text) = self.pipes.rule_at(cell, exit) {
                out.push(mw_mod_factory::rule_item(Some(exit), text));
                continue;
            }
            out.push(format!(
                "{}{exit}:{}",
                mw_mod_factory::LIST_PREFIX,
                keys(ids).join(",")
            ));
        }
        out
    }
}
