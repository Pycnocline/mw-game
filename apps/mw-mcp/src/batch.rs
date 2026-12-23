//! `mw_batch` 工具：在一次 MCP 调用内按顺序执行最多 64 步工具调用，减少多轮往返开销。

use crate::launch::Manager;
use crate::tools::{call_with, CallOutcome};
use serde_json::{json, Value};

/// 单次批处理允许的最大步数。
pub const MAX_BATCH_STEPS: usize = 64;

/// 顺序执行批处理步骤，传播 `list_changed`，禁止嵌套 `mw_batch`。
pub fn run(manager: &mut Manager, args: &Value) -> CallOutcome {
    let Some(steps) = args.get("steps").and_then(Value::as_array) else {
        return CallOutcome {
            value: Err("缺少 steps 数组参数".into()),
            list_changed: false,
        };
    };
    if steps.is_empty() {
        return CallOutcome {
            value: Err("steps 不能为空".into()),
            list_changed: false,
        };
    }
    if steps.len() > MAX_BATCH_STEPS {
        return CallOutcome {
            value: Err(format!(
                "steps 数量 {} 超过上限 {MAX_BATCH_STEPS}",
                steps.len()
            )),
            list_changed: false,
        };
    }
    let stop_on_error = args
        .get("stop_on_error")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let mut results = Vec::with_capacity(steps.len());
    let mut list_changed = false;
    let mut failed = false;
    let mut stopped = false;

    for (index, step) in steps.iter().enumerate() {
        let Some(tool) = step.get("tool").and_then(Value::as_str) else {
            failed = true;
            results.push(json!({
                "index": index,
                "tool": Value::Null,
                "ok": false,
                "error": "步骤缺少 tool 字符串字段",
            }));
            if stop_on_error {
                stopped = true;
                break;
            }
            continue;
        };
        if tool == "mw_batch" {
            failed = true;
            results.push(json!({
                "index": index,
                "tool": tool,
                "ok": false,
                "error": "不允许嵌套调用 mw_batch",
            }));
            if stop_on_error {
                stopped = true;
                break;
            }
            continue;
        }
        let step_args = step.get("args").cloned().unwrap_or_else(|| json!({}));
        let outcome = call_with(manager, tool, &step_args);
        list_changed |= outcome.list_changed;
        match outcome.value {
            Ok(val) => {
                results.push(json!({
                    "index": index,
                    "tool": tool,
                    "ok": true,
                    "result": val,
                }));
            }
            Err(err) => {
                failed = true;
                results.push(json!({
                    "index": index,
                    "tool": tool,
                    "ok": false,
                    "error": err,
                }));
                if stop_on_error {
                    stopped = true;
                    break;
                }
            }
        }
    }

    CallOutcome {
        value: Ok(json!({
            "ok": !failed,
            "completed": results.len(),
            "total": steps.len(),
            "stopped": stopped,
            "results": results,
        })),
        list_changed,
    }
}
