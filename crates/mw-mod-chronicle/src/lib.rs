//! 基地年表与只读外部通道。宿主保留身份 0，向模块提供经过领地过滤的变更和库存快照。
//! 宿主用 base 编号 名称 首位读者建站；record 编号 x y z 方块名、anchor 编号 快照号记录变化。
//! notify 编号 单调事件号 种类 数量入队，投递以基地号和投递号去重，ack 编号 投递号确认。
//! 非零身份仅支持获授权的 !基地 和 !库存 查询，网关必须以已验证的调用者编号提交命令。
//! 模块不连接外部服务，宿主订阅 Delivery 后自行投递。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]
mod actions;
mod persist;
mod queue;
mod views;
use mw_bridge::Outbox;
use mw_chronicle::Chronicle;
use mw_runtime::{BuildError, Builder, Context, Module, System, Wake};
use std::collections::{BTreeMap, BTreeSet};
pub use views::BaseView;
/// 世界年表和消息队列的共同存档域。
pub const CHRONICLE_ID: &str = "base:chronicle";
/// 安装年表、权限表和外部通道。
pub struct ChronicleModule;
impl Module for ChronicleModule {
    fn id(&self) -> &'static str {
        CHRONICLE_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("event");
        reg.ids(
            "event",
            ["base:chronicle_changed", "base:bridge_delivery"].map(String::from),
        )?;
        b.system(Archive::default())
    }
}
/// 提醒宿主重新查询已提交的变更。一个毫秒内的变更共用通知。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChronicleChanged {
    /// 与基地号一起用于去重的通知时刻。
    pub at_ms: u64,
    /// 变更所属基地。
    pub base: u32,
    /// 通知时保留的变更总数。
    pub changes: usize,
}
/// 一次待确认投递。断线重试保持投递号和正文不变。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delivery {
    /// 所属基地。
    pub base: u32,
    /// 基地内唯一的持久投递号。
    pub seq: u64,
    /// 发送尝试次数，初次为 1。
    pub attempt: u32,
    /// 规则库处理后的单行消息。
    pub text: String,
}
/// 不包含私有库存和正文的宿主诊断信息。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelView {
    /// 保留的分钟末次变更数。
    pub changes: usize,
    /// 最近接受的源事件号。
    pub last_event: u64,
    /// 已分配的最大投递号。
    pub last_delivery: u64,
    /// 尚未收到确认的投递号及已尝试次数。
    pub pending: BTreeMap<u64, u32>,
    /// 重试耗尽后仍未确认的条数。
    pub expired: u64,
}
/// 按基地编号查找诊断信息。对外只导出认证账户可见的年表。
#[derive(Clone, PartialEq, Eq)]
pub struct ChronicleSnapshot {
    /// 各基地独立限流和重试。
    pub bases: BTreeMap<u32, ChannelView>,
    private: BTreeMap<u32, views::Private>,
}
#[derive(Default)]
struct Archive {
    bases: BTreeMap<u32, Channel>,
}
struct Pending {
    attempt: u32,
    at: u64,
    text: String,
}
#[derive(Default)]
struct Channel {
    name: String,
    readers: BTreeSet<u64>,
    stock: BTreeMap<String, u64>,
    history: Chronicle,
    blocks: Vec<String>,
    labels: BTreeMap<String, u32>,
    queue: Outbox,
    last_event: u64,
    last_payload: String,
    last_delivery: u64,
    expired: u64,
    pending: BTreeMap<u64, Pending>,
    poll_at: Option<u64>,
    notify_at: Option<u64>,
    prune_at: Option<u64>,
}
impl Archive {
    fn next(&self) -> Wake {
        self.bases
            .values()
            .filter_map(Channel::due)
            .min()
            .map_or(Wake::Idle, Wake::At)
    }
}
impl System for Archive {
    type Snapshot = ChronicleSnapshot;
    fn name(&self) -> &'static str {
        CHRONICLE_ID
    }
    fn first_wake(&self) -> Wake {
        self.next()
    }
    fn wake_after_command(&self, _: u64) -> Option<Wake> {
        Some(self.next())
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        for (&base, ch) in &mut self.bases {
            if ch.due().is_some_and(|n| n <= ctx.now_ms()) {
                ch.tick(base, ctx);
                ctx.changed();
            }
        }
        self.next()
    }
    fn command_as(&mut self, who: u64, now: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        let text = std::str::from_utf8(payload).map_err(|_| "命令不是文本")?;
        if who == 0 {
            self.host(now, text)
        } else {
            self.lookup(who, text)
        }
    }
    fn snapshot(&self) -> Self::Snapshot {
        let bases = self
            .bases
            .iter()
            .map(|(&id, ch)| {
                (
                    id,
                    ChannelView {
                        changes: ch.history.len(id),
                        last_event: ch.last_event,
                        last_delivery: ch.last_delivery,
                        expired: ch.expired,
                        pending: ch.pending.iter().map(|(&k, q)| (k, q.attempt)).collect(),
                    },
                )
            })
            .collect();
        let private = self
            .bases
            .iter()
            .map(|(&id, ch)| (id, views::Private::project(id, ch)))
            .collect();
        ChronicleSnapshot { bases, private }
    }
    fn save(&self) -> Vec<u8> {
        self.encode()
    }
    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != 1 {
            return Err("年表版本不匹配".into());
        }
        Self::decode(bytes)
    }
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "chronicle",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["chronicle"],
    domains: &[CHRONICLE_ID],
};
