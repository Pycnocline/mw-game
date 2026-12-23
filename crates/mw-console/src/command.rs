//! 指令白名单。只描述经营操作，未在此声明的指令不能进入后续执行路径。
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scope {
    pub team: u32,
    pub base: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum ConsoleCommand {
    SetMachineEnabled {
        machine: u64,
        enabled: bool,
    },
    SetPriority {
        target: u64,
        level: u8,
    },
    SetLabel {
        target: u64,
        label: String,
    },
    PlaceOrder {
        /// 制作处理器下单时是配方名；请求桌下单时是要的物品键。
        recipe: String,
        qty: u32,
        deadline_ms: Option<u64>,
        /// 请求桌的方块坐标。宿主核对该桌属于指令范围内的队伍；缺省表示不指定。
        #[serde(default)]
        desk: Option<[i32; 3]>,
        /// 库网终端的方块坐标；给了就向库网下单，`recipe` 是产物的物品键。
        #[serde(default)]
        terminal: Option<[i32; 3]>,
    },
    /// 给 `at` 处的机器锁定配方编号；`None` 回到按料自动。
    SetRecipe {
        at: [i32; 3],
        recipe: Option<u32>,
    },
    CancelOrder {
        order: u64,
        /// 库网订单所在的终端坐标。
        #[serde(default)]
        terminal: Option<[i32; 3]>,
    },
    SetTarget {
        item: String,
        keep_at_least: u64,
        keep_at_most: Option<u64>,
        /// 维持库存的调度节点坐标；缺省表示不指定。
        #[serde(default)]
        node: Option<[i32; 3]>,
        /// 库网终端坐标；给了就让库网保持库存，与 `node` 二选一。
        #[serde(default)]
        terminal: Option<[i32; 3]>,
    },
    SetAlertSubscription {
        rule: u32,
        on: bool,
    },
    SetAlertRule {
        shared: bool,
    },
    #[serde(deserialize_with = "empty_payload")]
    SetStewardRule,
    #[serde(deserialize_with = "empty_payload")]
    SetBridgeChannel,
    #[serde(deserialize_with = "empty_payload")]
    SaveBlueprint,
    PostMessage {
        text: String,
    },
    #[serde(deserialize_with = "empty_payload")]
    PostRequest,
    ClaimRequest {
        id: u64,
    },
    CloseRequest {
        id: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Envelope {
    pub account: u64,
    pub device: u32,
    /// 设备内编号，交给 [crate::Ledger] 前由接线层映射为账户内唯一的编号。
    pub op: u64,
    pub scope: Scope,
    pub expect: Option<u64>,
    #[serde(deserialize_with = "checked_command")]
    pub cmd: ConsoleCommand,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParseError {
    UnknownCommand,
    BadArgument,
    MissingField(&'static str),
    InvalidJson,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stale {
    pub current: u64,
}

impl ConsoleCommand {
    pub fn validate(&self) -> Result<(), ParseError> {
        use ConsoleCommand::*;
        match self {
            SetLabel { label, .. } if label.len() > 32 => Err(ParseError::BadArgument),
            PlaceOrder { qty: 0, .. } => Err(ParseError::BadArgument),
            SetTarget {
                keep_at_least,
                keep_at_most: Some(max),
                ..
            } if max < keep_at_least => Err(ParseError::BadArgument),
            _ => Ok(()),
        }
    }
}

impl Envelope {
    pub fn from_json(s: &str) -> Result<Self, ParseError> {
        // 直接反序列化结构体以拒绝重复字段，避免先转为对象后同名字段互相覆盖。
        let envelope: Self = serde_json::from_str(s).map_err(|_| diagnose(s))?;
        Ok(envelope)
    }
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("指令只含整数、布尔值和字符串")
    }

    pub fn check_version(&self, current: u64) -> Result<(), Stale> {
        if self.expect.is_some_and(|n| n != current) {
            Err(Stale { current })
        } else {
            Ok(())
        }
    }
}

// 仅在解析失败时读取字段名分类，不依赖序列化库的英文错误文本。
fn diagnose(s: &str) -> ParseError {
    use ParseError::*;
    let Ok(value) = serde_json::from_str::<Value>(s) else {
        return InvalidJson;
    };
    let Some(fields) = value.as_object() else {
        return BadArgument;
    };
    let tag = fields
        .get("cmd")
        .unwrap_or(&value)
        .get("type")
        .and_then(Value::as_str);
    if let Some(name) = tag {
        if !matches!(
            name,
            "SetMachineEnabled"
                | "SetPriority"
                | "SetLabel"
                | "PlaceOrder"
                | "SetRecipe"
                | "CancelOrder"
                | "SetTarget"
                | "SetAlertSubscription"
                | "SetAlertRule"
                | "SetStewardRule"
                | "SetBridgeChannel"
                | "SaveBlueprint"
                | "PostMessage"
                | "PostRequest"
                | "ClaimRequest"
                | "CloseRequest"
        ) {
            return UnknownCommand;
        }
    }
    for key in ["account", "device", "op", "scope", "cmd"] {
        if !fields.contains_key(key) {
            return MissingField(key);
        }
    }
    if fields["cmd"]
        .as_object()
        .is_some_and(|o| !o.contains_key("type"))
    {
        return MissingField("type");
    }
    BadArgument
}

// 内部标记的无参数变体默认会忽略额外字段。按空结构体读取，拒绝夹带载荷。
fn empty_payload<'de, D: serde::Deserializer<'de>>(d: D) -> Result<(), D::Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Empty {}
    Empty::deserialize(d).map(|_| ())
}

fn checked_command<'de, D: serde::Deserializer<'de>>(d: D) -> Result<ConsoleCommand, D::Error> {
    let cmd = ConsoleCommand::deserialize(d)?;
    cmd.validate()
        .map_err(|_| serde::de::Error::custom("指令参数无效"))?;
    Ok(cmd)
}
