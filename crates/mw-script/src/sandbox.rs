//! Luau 虚拟机的搭建、限额和单次调用。

use crate::{ScriptError, ITEM_BUDGET, MEMORY_LIMIT, TOTAL_BUDGET};
use mlua::{Function, Lua, LuaOptions, StdLib, Table, Value, VmState};
use mw_filter::ItemFacts;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::Arc;

/// 用掉的运行量。超限的标记单独记：脚本用 `pcall` 吞掉错误也照样判失败。
#[derive(Default)]
struct Meter {
    item: AtomicU64,
    total: AtomicU64,
    over: AtomicBool,
}

pub(crate) struct Script {
    lua: Lua,
    accept: Function,
    meter: Arc<Meter>,
}

/// 去掉能加载代码、改环境、引入不确定性或向外输出的内置项。
const REMOVED: [&str; 8] = [
    "require",
    "loadstring",
    "getfenv",
    "setfenv",
    "newproxy",
    "collectgarbage",
    "gcinfo",
    "print",
];

fn machine(meter: &Arc<Meter>) -> mlua::Result<Lua> {
    let libs = StdLib::MATH | StdLib::TABLE | StdLib::STRING | StdLib::BIT | StdLib::UTF8;
    let lua = Lua::new_with(libs, LuaOptions::default())?;
    lua.set_memory_limit(MEMORY_LIMIT)?;
    let globals = lua.globals();
    for name in REMOVED {
        globals.set(name, Value::Nil)?;
    }
    let math: Table = globals.get("math")?;
    math.set("random", Value::Nil)?;
    math.set("randomseed", Value::Nil)?;
    let meter = meter.clone();
    lua.set_interrupt(move |_| {
        let item = meter.item.fetch_add(1, Relaxed);
        let total = meter.total.fetch_add(1, Relaxed);
        if item >= ITEM_BUDGET || total >= TOTAL_BUDGET {
            meter.over.store(true, Relaxed);
            return Err(mlua::Error::runtime("运行量超限"));
        }
        Ok(VmState::Continue)
    });
    lua.sandbox(true)?;
    Ok(lua)
}

/// 从 `rule:3: 原因` 里取出行号和原因。
fn split(message: &str) -> (Option<u32>, String) {
    let first = message.lines().next().unwrap_or_default();
    if let Some((_, rest)) = first.split_once("rule:") {
        if let Some((line, why)) = rest.split_once(':') {
            if let Ok(n) = line.parse() {
                return (Some(n), why.trim().to_owned());
            }
        }
    }
    (None, first.to_owned())
}

fn failure(meter: &Meter, error: mlua::Error) -> ScriptError {
    if meter.over.load(Relaxed) {
        return ScriptError::Budget;
    }
    match error {
        mlua::Error::MemoryError(_) => ScriptError::Memory,
        mlua::Error::SyntaxError { message, .. } => {
            let (line, message) = split(&message);
            ScriptError::Syntax { line, message }
        }
        other => {
            let (line, message) = split(&other.to_string());
            ScriptError::Runtime { line, message }
        }
    }
}

impl Script {
    pub(crate) fn load(source: &str) -> Result<Self, ScriptError> {
        let meter = Arc::new(Meter::default());
        let lua = machine(&meter).map_err(|e| failure(&meter, e))?;
        lua.load(source)
            .set_name("=rule")
            .exec()
            .map_err(|e| failure(&meter, e))?;
        if meter.over.load(Relaxed) {
            return Err(ScriptError::Budget);
        }
        let accept = lua
            .globals()
            .get::<Function>("accept")
            .map_err(|_| ScriptError::NoAccept)?;
        Ok(Self { lua, accept, meter })
    }

    fn item(&self, facts: &ItemFacts) -> mlua::Result<Table> {
        let t = self.lua.create_table()?;
        t.set("key", facts.key)?;
        t.set("name", facts.name)?;
        t.set("category", facts.category)?;
        t.set("stack", facts.stack)?;
        t.set("food", facts.food)?;
        t.set("tool", facts.tool)?;
        t.set_readonly(true);
        Ok(t)
    }

    pub(crate) fn accept(&self, facts: &ItemFacts) -> Result<bool, ScriptError> {
        self.meter.item.store(0, Relaxed);
        let result = self
            .item(facts)
            .and_then(|item| self.accept.call::<Value>(item));
        if self.meter.over.load(Relaxed) {
            return Err(ScriptError::Budget);
        }
        let value = result.map_err(|e| failure(&self.meter, e))?;
        Ok(!matches!(value, Value::Nil | Value::Boolean(false)))
    }
}
