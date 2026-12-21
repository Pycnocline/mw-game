//! 区域通行、货运门和封印区。门端点的能量、发送槽和接收空间均由宿主交接。
//!
//! `gate 门槛 标签` 按建造序号登记接收端，`supply 能量 发货量 接收空间` 入账，
//! `dial 序号 距离段数`、`accept 人员开关 货运开关`、`close` 控制链路。
//! `pass 载具等级` 按底座身份和当前区域门槛检查，返回目的地地址。
//! `trial 区号 数量` 只接收宿主已核对品类并扣料的交付，窗口左开右闭。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod codec;
mod command;
mod later;
use mw_gates::world_gate_network_later::GateSignal;
use mw_gates::world_gated_realm_later::{Entrance, RecordPanel};
use mw_gates::{
    Address, AddressBook, Ends, Link, LinkPhase, Rules, Trial, TrialProgress, TrialState,
};
use mw_runtime::{BuildError, Builder, Context, Module, System, Wake};
use std::collections::{BTreeMap, BTreeSet};

/// 区域门与试炼的共同系统标识。
pub const GATES_ID: &str = "base:gates";
/// 按世界种子构建地址簿和门。
pub struct GatesModule;
impl Module for GatesModule {
    fn id(&self) -> &'static str {
        GATES_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids(
            "block",
            [
                "base:gate_controller",
                "base:gate_cargo_port",
                "base:gate_dial_pad",
                "base:realm_pedestal",
            ]
            .map(str::to_owned)
            .into_iter()
            .chain((1..=6).map(|n| format!("base:trial_altar_{n}"))),
        )?;
        reg.kind("item");
        reg.ids("item", ["base:gate_address_book".to_owned()])?;
        b.system(Gates {
            seed: b.seed(),
            ..Default::default()
        })
    }
}

/// 封印区解封或门结算提醒，实际账目在快照中。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateEvent {
    /// 货运门到达一个新的结算边界。
    Settled(LinkPhase),
    /// 一个区域首次永久解封。
    Unlocked(u8),
    /// 门信号口输出：通道开启、来电或关闭。
    Signal(GateSignal),
    /// 首个封印区解封奖杯。
    FirstUnseal,
    /// 六区全部解封奖杯，附各区解封时刻（按区编号）。
    AllUnsealed([u64; 6]),
}

/// 当前世界的门网络和生产试炼进度。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GatesSnapshot {
    /// 按建造序号保存目的地与通行门槛。
    pub destinations: Vec<(Address, u8)>,
    /// 拨号中的或最后一次成功拨通的目的地及阶段。
    pub link: Option<(Address, LinkPhase)>,
    /// 调用端可用能量。
    pub energy: u64,
    /// 发出、在途、接收和剩余容量。
    pub ends: Ends,
    /// 各玩家最后通过的地址。
    pub passages: BTreeMap<u64, Address>,
    /// 各区窗口内累计、是否解封及供奉产出。
    pub trials: BTreeMap<u8, (TrialProgress, u64)>,
    /// 各区试炼窗口内累计量的历史最高值，只升不降。
    pub records: BTreeMap<u8, u32>,
    /// 封印区入口是否已被激活件永久开启。
    pub entrance_open: bool,
}

#[derive(Default)]
struct Gates {
    seed: u64,
    book: AddressBook,
    view: GatesSnapshot,
    link: Option<Link>,
    due: Option<u64>,
    trials: BTreeMap<u8, TrialState>,
    expiry: BTreeSet<(u64, u8)>,
    unlocked: BTreeSet<u8>,
    notify: Option<u64>,
    last_phase: Option<LinkPhase>,
    sig_at: Option<u64>,
    records: BTreeMap<u8, RecordPanel>,
    entrance: Entrance,
}

impl Gates {
    fn next(&self) -> Wake {
        [
            self.due,
            self.expiry.first().map(|p| p.0),
            self.notify,
            self.sig_at,
        ]
        .into_iter()
        .flatten()
        .min()
        .map_or(Wake::Idle, Wake::At)
    }
    fn update_trial(&mut self, zone: u8, now: u64, n: u32) -> Result<TrialProgress, String> {
        let t = Trial::for_zone(zone).ok_or("区域无效")?;
        let state = self.trials.entry(zone).or_default();
        let progress = state.try_deliver(&t, now, n)?;
        self.view.trials.insert(zone, (progress, state.refined()));
        self.records
            .entry(zone)
            .or_default()
            .observe(progress.in_window);
        Ok(progress)
    }
}

impl System for Gates {
    type Snapshot = GatesSnapshot;
    fn name(&self) -> &'static str {
        GATES_ID
    }
    fn writes(&self) -> &[&'static str] {
        &["base:gate_ends", "base:trial_windows"]
    }
    fn first_wake(&self) -> Wake {
        Wake::Idle
    }
    fn wake_after_command(&self, _: u64) -> Option<Wake> {
        Some(self.next())
    }

    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let now = ctx.now_ms();
        if self.notify.is_some_and(|t| t <= now) {
            self.announce_unlocks(ctx);
            self.notify = None;
        }
        if self.sig_at.is_some_and(|t| t <= now) {
            self.sig_at = None;
            self.emit_signal(ctx);
            ctx.changed();
        }
        if self.due.is_some_and(|t| t <= now) {
            self.due = None;
            if let Some(link) = &mut self.link {
                link.advance_to(
                    &Rules::default(),
                    &mut self.view.energy,
                    &mut self.view.ends,
                    now,
                );
                if link.phase() != LinkPhase::Closed {
                    self.due = now.checked_add(1000);
                }
                ctx.emit(GateEvent::Settled(link.phase()));
                self.emit_signal(ctx);
                ctx.changed();
            }
        }
        while let Some(&(at, zone)) = self.expiry.first() {
            if at > now {
                break;
            }
            self.expiry.pop_first();
            self.update_trial(zone, now, 0)
                .expect("已验证试炼时间与区域");
            ctx.changed();
        }
        self.next()
    }

    fn command_as(&mut self, player: u64, now: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        self.execute(player, now, payload)
    }

    fn snapshot(&self) -> GatesSnapshot {
        let mut v = self.view.clone();
        v.link = self.link.as_ref().map(|l| (l.target(), l.phase()));
        v.records = self.records.iter().map(|(z, r)| (*z, r.best())).collect();
        v.entrance_open = self.entrance.is_open();
        v
    }
    fn save(&self) -> Vec<u8> {
        self.encode()
    }
    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != self.version() {
            return Err("通行域版本不符".into());
        }
        Self::decode(self.seed, bytes)
    }
}

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "gates",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["gates"],
    domains: &[GATES_ID],
};
