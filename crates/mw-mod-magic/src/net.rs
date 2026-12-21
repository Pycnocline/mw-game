//! 谐质存储网络系统：终端和端口共用一个系统，端口按坐标连到终端，同一终端的端口共享一张网。
//!
//! 命令同站点宿主：`<操作> x y z 参数…`。`place x y z [种类 参数…]` 的种类取 `terminal`（缺省）、
//! `converter`、`supply`、`import`、`export`；终端的操作同 [`crate::store`]；端口再有
//! `link 终端x 终端y 终端z`（距离不超过 [`LINK_RANGE`]）与 [`crate::net_port`] 里的设置与 `fill`/`drain`。
//! 端口只在绝对整秒结算，所以结果与推进步长、刷新频率无关；终端拆除时端口自动断开。
//! 全部操作先校验再生效，失败不改状态。

use crate::net_port::{receipt, Port, PortKind, Side};
use crate::net_tank::{Tank, TankKind};
use crate::store::{EssenceStore, StoreView, STORE_ID};
use crate::tuning::LINK_RANGE;
use mw_runtime::sites::{parse, Site};
use mw_runtime::{BlockPos, Context, System, Wake};
use std::collections::BTreeMap;

/// 端口的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortView {
    /// 种类。
    pub kind: PortKind,
    /// 连着的终端。
    pub link: Option<BlockPos>,
    /// 罐侧缓冲里的谐质。
    pub buffer: BTreeMap<mw_magic::magic_essence_network_storage::Kind, u32>,
}

/// 整个系统的只读视图。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NetView {
    /// 各终端。
    pub terminals: BTreeMap<BlockPos, StoreView>,
    /// 各端口。
    pub ports: BTreeMap<BlockPos, PortView>,
    /// 各谐罐。
    pub tanks: BTreeMap<BlockPos, TankView>,
}

/// 谐罐的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TankView {
    /// 档位。
    pub kind: TankKind,
    /// 罐里的谐质。
    pub held: BTreeMap<mw_magic::magic_essence_network_storage::Kind, u32>,
}

/// 谐质存储网络系统。
#[derive(Clone, Debug, Default)]
pub struct EssenceNet {
    pub(crate) terminals: BTreeMap<BlockPos, EssenceStore>,
    pub(crate) ports: BTreeMap<BlockPos, Port>,
    pub(crate) tanks: BTreeMap<BlockPos, Tank>,
    /// 已结算到的整秒时刻。
    pub(crate) settled: u64,
    /// 上一次结算还有谐质在动，或刚收到命令。
    pub(crate) active: bool,
}

fn second(ms: u64) -> u64 {
    ms - ms % 1000
}

impl EssenceNet {
    pub(crate) fn occupied(&self, p: BlockPos) -> bool {
        self.terminals.contains_key(&p)
            || self.ports.contains_key(&p)
            || self.tanks.contains_key(&p)
    }

    fn place(&mut self, pos: BlockPos, args: &[&str]) -> Result<(), String> {
        if self.occupied(pos) {
            return Err("此位置已有设备".into());
        }
        match args {
            [] => {
                self.terminals.insert(pos, EssenceStore::place(&[])?);
            }
            ["terminal", rest @ ..] => {
                self.terminals.insert(pos, EssenceStore::place(rest)?);
            }
            [k] => {
                if let Some(t) = TankKind::ALL.into_iter().find(|t| t.key() == *k) {
                    self.tanks.insert(pos, Tank::new(t));
                } else {
                    let kind = PortKind::from_key(k).ok_or("未知设备种类")?;
                    self.ports.insert(pos, Port::new(kind));
                }
            }
            _ => return Err("放置参数不对".into()),
        }
        Ok(())
    }

    fn link(&mut self, pos: BlockPos, args: &[&str]) -> Result<(), String> {
        let [x, y, z] = args else {
            return Err("连线要三个终端坐标".into());
        };
        let to = BlockPos::new(parse(x)?, parse(y)?, parse(z)?);
        if !self.terminals.contains_key(&to) {
            return Err("那里没有存储终端".into());
        }
        let far = [pos.x - to.x, pos.y - to.y, pos.z - to.z]
            .iter()
            .any(|d| d.abs() > LINK_RANGE);
        if far {
            return Err(format!("超出连线距离（{LINK_RANGE} 格）"));
        }
        self.ports.get_mut(&pos).ok_or("此位置没有端口")?.link = Some(to);
        Ok(())
    }

    /// `set tank x y z` 把端口接到贴着的谐罐上，`set tank none` 拆开。
    fn attach(&mut self, pos: BlockPos, args: &[&str]) -> Result<(), String> {
        let to = match args {
            ["none"] => None,
            [x, y, z] => Some(BlockPos::new(parse(x)?, parse(y)?, parse(z)?)),
            _ => return Err("接罐要三个坐标或 none".into()),
        };
        let port = self.ports.get_mut(&pos).ok_or("此位置没有端口")?;
        if let Some(t) = to {
            if port.kind == PortKind::Supply {
                return Err("供给口贴在设备上，不接谐罐".into());
            }
            if !self.tanks.contains_key(&t) {
                return Err("那里没有谐罐".into());
            }
            let apart = i64::from(pos.x).abs_diff(t.x.into())
                + i64::from(pos.y).abs_diff(t.y.into())
                + i64::from(pos.z).abs_diff(t.z.into());
            if apart != 1 {
                return Err("端口要贴着谐罐".into());
            }
        }
        port.tank = to;
        Ok(())
    }

    fn dismantle(&mut self, pos: BlockPos) -> Result<Vec<u8>, String> {
        if let Some(t) = self.terminals.get(&pos) {
            let receipt = t.clone().dismantle(None)?;
            self.terminals.remove(&pos);
            for p in self.ports.values_mut().filter(|p| p.link == Some(pos)) {
                p.link = None;
            }
            return Ok(receipt);
        }
        if let Some(t) = self.tanks.remove(&pos) {
            for p in self.ports.values_mut().filter(|p| p.tank == Some(pos)) {
                p.tank = None;
            }
            return Ok(receipt(&t.held));
        }
        let port = self.ports.remove(&pos).ok_or("此位置没有设备")?;
        Ok(port.receipt())
    }

    fn run(&mut self, text: &str) -> Result<Vec<u8>, String> {
        let words: Vec<_> = text.split_ascii_whitespace().collect();
        let [op, x, y, z, args @ ..] = words.as_slice() else {
            return Err("需要操作和三个坐标".into());
        };
        let pos = BlockPos::new(parse(x)?, parse(y)?, parse(z)?);
        match *op {
            "place" => self.place(pos, args).map(|()| Vec::new()),
            "dismantle" => self.dismantle(pos),
            "link" => self.link(pos, args).map(|()| Vec::new()),
            "set" if args.first() == Some(&"tank") => {
                self.attach(pos, &args[1..]).map(|()| Vec::new())
            }
            _ => {
                if let Some(t) = self.tanks.get_mut(&pos) {
                    t.edit(op, args)
                } else if let Some(t) = self.terminals.get_mut(&pos) {
                    let mut next = t.clone();
                    let out = next.edit(op, args)?;
                    *t = next;
                    Ok(out)
                } else {
                    let p = self.ports.get_mut(&pos).ok_or("此位置没有设备")?;
                    let mut next = p.clone();
                    let out = next.edit(op, args)?;
                    *p = next;
                    Ok(out)
                }
            }
        }
    }

    /// 结算一个整秒，返回是否有谐质移动。端口按坐标序，结果确定。
    fn step(&mut self) -> bool {
        let mut moved = false;
        for port in self.ports.values_mut() {
            if let Some(t) = port.link.and_then(|l| self.terminals.get_mut(&l)) {
                let side = port
                    .tank
                    .and_then(|p| self.tanks.get_mut(&p))
                    .map(|tank| Side {
                        cap: tank.kind.capacity(),
                        single: true,
                        held: &mut tank.held,
                    });
                moved |= port.step(t.net_mut(), side);
            }
        }
        moved
    }

    fn wake(&self) -> Wake {
        if self.active {
            Wake::At(self.settled + 1000)
        } else {
            Wake::Idle
        }
    }

    /// 只读视图。
    pub fn view(&self) -> NetView {
        NetView {
            terminals: self.terminals.iter().map(|(p, t)| (*p, t.view())).collect(),
            ports: self
                .ports
                .iter()
                .map(|(p, v)| {
                    let view = PortView {
                        kind: v.kind,
                        link: v.link,
                        buffer: v.buf.clone(),
                    };
                    (*p, view)
                })
                .collect(),
            tanks: self
                .tanks
                .iter()
                .map(|(p, t)| {
                    let view = TankView {
                        kind: t.kind,
                        held: t.held.clone(),
                    };
                    (*p, view)
                })
                .collect(),
        }
    }
}

impl System for EssenceNet {
    type Snapshot = NetView;
    fn name(&self) -> &'static str {
        STORE_ID
    }
    fn first_wake(&self) -> Wake {
        self.wake()
    }
    fn wake_after_command(&self, _: u64) -> Option<Wake> {
        Some(self.wake())
    }
    fn command(&mut self, now: u64, bytes: &[u8]) -> Result<Vec<u8>, String> {
        let text = std::str::from_utf8(bytes).map_err(|_| "站点操作须为有效文本")?;
        let mut next = self.clone();
        let out = next.run(text)?;
        if !self.active {
            next.settled = second(now);
        }
        next.active = !next.ports.is_empty();
        *self = next;
        Ok(out)
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let now = ctx.now_ms();
        let mut moved = false;
        while self.active && self.settled + 1000 <= now {
            let m = self.step();
            self.settled += 1000;
            moved |= m;
            if !m {
                // 没有谐质在动：此后到现在都不会再动，直接跳到当前整秒并休眠。
                self.settled = second(now);
                self.active = false;
            }
        }
        if moved {
            ctx.changed();
        }
        self.wake()
    }
    fn snapshot(&self) -> NetView {
        self.view()
    }
    fn save(&self) -> Vec<u8> {
        self.encode()
    }
    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != self.version() {
            return Err("未知存储网络版本".into());
        }
        Self::decode(bytes)
    }
}
