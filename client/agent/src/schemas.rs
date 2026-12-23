//! 代理工具清单与 JSON Schema，供遥测探针 `tools` 命令与 MCP 服务映射使用。

use serde_json::{json, Value};

/// 返回全部无头代理命令的工具定义数组。
pub fn tool_schemas() -> Value {
    json!([
        tool("agent.state", "读取状态", "返回当前模式、界面窗口、玩家位姿与体征、手持物品、准星目标、游戏时间与天气。", json!({"type": "object", "properties": {}}), true),
        tool("agent.inventory", "读取背包", "返回快捷栏下标、光标物品、非空背包、副手、饰品、背部与升级槽。", json!({"type": "object", "properties": {}}), true),
        tool("agent.look", "调整视角", "按偏航/俯仰角（弧度）或目标世界坐标 [x,y,z] 调整视角。", json!({"type": "object", "properties": {"yaw": {"type": "number"}, "pitch": {"type": "number"}, "at": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3}}}), false),
        tool("agent.act", "执行输入", "按固定步长 0.05 秒按住逻辑输入（移动、跳跃、潜行、疾跑、攻击、使用、中键选取、切换快捷栏）持续若干游戏秒。", json!({"type": "object", "properties": {"forward": {"type": "boolean"}, "back": {"type": "boolean"}, "left": {"type": "boolean"}, "right": {"type": "boolean"}, "jump": {"type": "boolean"}, "sneak": {"type": "boolean"}, "sprint": {"type": "boolean"}, "attack": {"type": "boolean"}, "use": {"type": "boolean"}, "pick": {"type": "boolean"}, "slot": {"type": "integer", "minimum": 0, "maximum": 8}, "scroll": {"type": "integer"}, "seconds": {"type": "number", "minimum": 0, "maximum": 600}}}), false),
        tool("agent.wait", "推进时间", "不输入任何操作，按固定步长 0.05 秒推进指定游戏秒数。", json!({"type": "object", "required": ["seconds"], "properties": {"seconds": {"type": "number", "minimum": 0, "maximum": 600}}}), false),
        tool(
            "agent.blocks",
            "查询区域方块",
            "查询指定立方体或半径内（体积上限 4096）的非空气方块。",
            json!({
                "type": "object",
                "properties": {
                    "min": {"type": "array", "items": {"type": "integer"}, "minItems": 3, "maxItems": 3},
                    "max": {"type": "array", "items": {"type": "integer"}, "minItems": 3, "maxItems": 3},
                    "center": {"type": "array", "items": {"type": "integer"}, "minItems": 3, "maxItems": 3},
                    "radius": {"type": "integer", "minimum": 0, "maximum": 8}
                }
            }),
            true
        ),
        tool(
            "agent.find",
            "查找方块",
            "在玩家周围已载入区块内查找指定方块（最多 32 个最近坐标）。",
            json!({
                "type": "object",
                "required": ["block"],
                "properties": {
                    "block": {"type": "string"},
                    "radius": {"type": "integer", "minimum": 1, "maximum": 64}
                }
            }),
            true
        ),
        tool(
            "agent.command",
            "执行命令",
            "执行斜杠聊天命令（支持 /help /gamemode /tp /time /weather /give /clear /setblock /fly /pos /seed /heal）。",
            json!({
                "type": "object",
                "required": ["text"],
                "properties": {"text": {"type": "string"}}
            }),
            false
        ),
        tool(
            "agent.action",
            "结构化动作",
            "提交结构化动作到 VoxelGame::queue_action（type: inv|container|craft|palette|throw|break|use_block|pickup）。",
            json!({
                "type": "object",
                "required": ["type"],
                "properties": {
                    "type": {"type": "string", "enum": ["inv", "container", "craft", "palette", "throw", "break", "use_block", "pickup"]},
                    "kind": {"type": "integer"},
                    "slot": {"type": "integer"},
                    "slot2": {"type": "integer"},
                    "button": {"type": "integer"},
                    "count": {"type": "integer"},
                    "dim": {"type": "integer"},
                    "mode": {"type": "integer"},
                    "from": {"type": "integer"},
                    "face": {"type": "integer"},
                    "hand": {"type": "integer"},
                    "look": {"type": "integer"},
                    "drop_id": {"type": "integer"},
                    "item": {},
                    "pos": {"type": "array", "items": {"type": "integer"}, "minItems": 3, "maxItems": 3}
                }
            }),
            false
        ),
        tool(
            "agent.interact",
            "右键交互方块",
            "瞄准指定坐标方块中心并右键交互（尝试打开箱子、熔炉、工作台或机器窗口）。",
            json!({
                "type": "object",
                "required": ["pos"],
                "properties": {
                    "pos": {"type": "array", "items": {"type": "integer"}, "minItems": 3, "maxItems": 3}
                }
            }),
            false
        ),
        tool(
            "agent.window",
            "读取窗口",
            "返回当前打开窗口的类型、槽位、按钮与进度信息。",
            json!({"type": "object", "properties": {}}),
            true
        ),
        tool(
            "agent.window_click",
            "操作窗口",
            "在当前打开窗口点击槽位（slot/kind/count）或按钮（button: close|craft）。",
            json!({
                "type": "object",
                "properties": {
                    "slot": {"type": "integer"},
                    "kind": {"type": "integer"},
                    "count": {"type": "integer"},
                    "mode": {"type": "integer"},
                    "button": {"type": "string"}
                }
            }),
            false
        ),
        tool(
            "agent.events",
            "读取事件",
            "增量返回序号大于 since 的事件（聊天、提示、操作结果、死亡、存档）。",
            json!({
                "type": "object",
                "properties": {"since": {"type": "integer", "minimum": 0}}
            }),
            true
        ),
        tool(
            "agent.save",
            "保存世界",
            "将当前世界保存到存档目录。",
            json!({"type": "object", "properties": {}}),
            false
        ),
        tool(
            "agent.quit",
            "退出代理",
            "保存当前世界并请求退出进程。",
            json!({"type": "object", "properties": {}}),
            false
        ),
        tool(
            "agent.world",
            "新建或打开世界",
            "在无头宿主内新建或打开另一个世界（支持 seed、trial、creative、dir、flat）。",
            json!({
                "type": "object",
                "properties": {
                    "seed": {"type": "integer"},
                    "trial": {"type": "string"},
                    "creative": {"type": "boolean"},
                    "dir": {"type": "string"},
                    "flat": {"type": "boolean"}
                }
            }),
            false
        ),
        tool(
            "agent.goto",
            "寻路行走",
            "使用 A* 在已载入方块上规划路径并按固定步长 0.05 秒走到目标格。",
            json!({
                "type": "object",
                "required": ["pos"],
                "properties": {
                    "pos": {"type": "array", "items": {"type": "integer"}, "minItems": 3, "maxItems": 3}
                }
            }),
            false
        ),
        tool(
            "agent.actors",
            "列出生物与残影",
            "列出半径内的活跃生物（含受击变红强度）与死亡倒地下沉残影。",
            json!({
                "type": "object",
                "properties": {
                    "radius": {"type": "number", "minimum": 0.5, "maximum": 128},
                    "kind": {"type": "string"}
                }
            }),
            true
        ),
        tool(
            "agent.drops",
            "列出地面掉落物",
            "列出半径内的地面掉落物（物品键、数量、坐标、距离）。",
            json!({
                "type": "object",
                "properties": {
                    "radius": {"type": "number", "minimum": 0.5, "maximum": 128}
                }
            }),
            true
        ),
        tool(
            "agent.spawn_actor",
            "生成生物",
            "在单机世界指定位置或玩家前方生成一只指定种类的生物。",
            json!({
                "type": "object",
                "required": ["kind"],
                "properties": {
                    "kind": {"type": "string"},
                    "pos": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3},
                    "ahead": {"type": "number", "minimum": 0.5, "maximum": 32},
                    "residency": {"type": "string", "enum": ["persistent", "ephemeral"]}
                }
            }),
            false
        ),
        tool(
            "agent.set_blocks",
            "批量放置方块",
            "一次批量写入最多 512 格方块（支持 blocks 列表或 min/max/block 填充），便于快速搭建水池、熔岩坑或测试场地。",
            json!({
                "type": "object",
                "properties": {
                    "min": {"type": "array", "items": {"type": "integer"}, "minItems": 3, "maxItems": 3},
                    "max": {"type": "array", "items": {"type": "integer"}, "minItems": 3, "maxItems": 3},
                    "block": {"type": "string"},
                    "blocks": {"type": "array", "items": {"type": "object"}}
                }
            }),
            false
        ),
        tool(
            "agent.trials",
            "列出试玩场景",
            "列出全部内置功能试玩场景及分类、模式与初始物品。",
            json!({"type": "object", "properties": {}}),
            true
        )
    ])
}

fn tool(name: &str, title: &str, desc: &str, schema: Value, read_only: bool) -> Value {
    json!({
        "name": name,
        "title": title,
        "description": desc,
        "inputSchema": schema,
        "readOnly": read_only,
    })
}
