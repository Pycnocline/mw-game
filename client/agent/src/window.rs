//! 窗口状态与窗口点击：表示当前打开的方块界面并提供内容查询。

use crate::query::err;
use crate::session::Session;
use mw_play::{Action, ContainerOp};
use mw_world::BlockPos;
use serde_json::{json, Value};

/// 当前通过右键打开的方块窗口。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpenWindow {
    /// 箱子或抽屉。
    Chest(BlockPos),
    /// 底座熔炉。
    Furnace(BlockPos),
    /// 工作台。
    Bench,
    /// 工厂机器。
    Machine(BlockPos),
    /// 库网终端。
    Vault(BlockPos),
    /// 储罐或站点页。
    Tank(BlockPos),
    /// 分拣管或筛管名单。
    Sorter(BlockPos),
}

impl OpenWindow {
    /// 对外表示的窗口标识。
    pub fn screen_name(&self) -> &'static str {
        match self {
            Self::Chest(_) => "chest",
            Self::Furnace(_) => "furnace",
            Self::Bench => "workbench",
            Self::Machine(_) => "machine",
            Self::Vault(_) => "vault",
            Self::Tank(_) => "tank",
            Self::Sorter(_) => "sorter",
        }
    }
}

/// 处理 `agent.window`。
pub fn query(s: &mut Session) -> Value {
    let Some(win) = s.window.clone() else {
        return json!({"ok": true, "open": false, "window": Value::Null, "slots": [], "buttons": []});
    };
    match win {
        OpenWindow::Chest(pos) => {
            let slots = s
                .game
                .chest_at(pos)
                .map(|c| {
                    let g = c.read().unwrap_or_else(|e| e.into_inner());
                    g.slots()
                        .iter()
                        .enumerate()
                        .filter_map(|(i, st)| {
                            st.map(|st| {
                                json!({
                                    "slot": i,
                                    "item": s.items.get(st.item).key.clone(),
                                    "count": st.count
                                })
                            })
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            json!({
                "ok": true, "open": true, "window": "chest",
                "pos": [pos.x, pos.y, pos.z], "slots": slots, "buttons": []
            })
        }
        OpenWindow::Furnace(pos) => {
            let (slots, progress_ms, duration_ms, fuel_left_ms, fuel_max_ms) = s
                .game
                .furnace_at(pos)
                .map(|f| {
                    let g = f.read().unwrap_or_else(|e| e.into_inner());
                    let slots = (0..4)
                        .filter_map(|i| {
                            g.slot(i).map(|st| {
                                json!({
                                    "slot": i,
                                    "item": s.items.get(st.item).key.clone(),
                                    "count": st.count
                                })
                            })
                        })
                        .collect::<Vec<_>>();
                    (
                        slots,
                        g.progress_ms,
                        g.duration_ms,
                        g.fuel_left_ms,
                        g.fuel_max_ms,
                    )
                })
                .unwrap_or_default();
            json!({
                "ok": true, "open": true, "window": "furnace",
                "pos": [pos.x, pos.y, pos.z],
                "slots": slots, "buttons": [],
                "progress_ms": progress_ms, "duration_ms": duration_ms,
                "fuel_left_ms": fuel_left_ms, "fuel_max_ms": fuel_max_ms,
            })
        }
        OpenWindow::Bench => {
            json!({"ok": true, "open": true, "window": "workbench", "slots": [], "buttons": ["craft"]})
        }
        OpenWindow::Machine(pos) => {
            let status = s.game.machine_status(pos, &s.items).unwrap_or_default();
            let slots = s
                .game
                .industry()
                .and_then(|ind| {
                    ind.read_machine(pos, |u| {
                        let mut out = Vec::new();
                        for (id, n) in u.input.items() {
                            if n > 0 {
                                let key = s.items.get(mw_items::ItemId(id)).key.clone();
                                out.push(json!({"side": "input", "item": key, "count": n}));
                            }
                        }
                        for (id, n) in u.output.items() {
                            if n > 0 {
                                let key = s.items.get(mw_items::ItemId(id)).key.clone();
                                out.push(json!({"side": "output", "item": key, "count": n}));
                            }
                        }
                        out
                    })
                })
                .unwrap_or_default();
            json!({
                "ok": true, "open": true, "window": "machine",
                "pos": [pos.x, pos.y, pos.z], "status": status, "slots": slots, "buttons": []
            })
        }
        other => {
            json!({"ok": true, "open": true, "window": other.screen_name(), "slots": [], "buttons": []})
        }
    }
}

/// 处理 `agent.window_click`：在当前打开的窗口里点击槽位或按钮。
pub fn click(s: &mut Session, req: &Value) -> Value {
    let Some(win) = s.window.clone() else {
        return err("当前没有打开的窗口");
    };
    if let Some(btn) = req.get("button").and_then(Value::as_str) {
        if btn == "close" {
            s.window = None;
            return json!({"ok": true, "window": Value::Null});
        }
        if let (OpenWindow::Bench, "craft") = (&win, btn) {
            let mode = req.get("mode").and_then(Value::as_u64).unwrap_or(1) as u8;
            return crate::action::run_action(s, Action::Craft { dim: 3, mode });
        }
        return err(&format!("窗口 {} 不支持按钮：{btn}", win.screen_name()));
    }
    let Some(slot) = req.get("slot").and_then(Value::as_u64) else {
        return err("需要提供 slot 或 button 参数");
    };
    let kind = req.get("kind").and_then(Value::as_u64).unwrap_or(2) as u8;
    let count = req.get("count").and_then(Value::as_u64).unwrap_or(1) as u32;
    let pos: BlockPos = match win {
        OpenWindow::Chest(p) | OpenWindow::Furnace(p) => p,
        other => {
            return err(&format!("窗口 {} 不支持槽位点击", other.screen_name()));
        }
    };
    crate::action::run_action(
        s,
        Action::Container {
            pos: [pos.x, pos.y, pos.z],
            op: ContainerOp {
                kind,
                slot: slot as u16,
                count,
            },
        },
    )
}
