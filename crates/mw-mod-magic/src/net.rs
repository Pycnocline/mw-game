//! 谐质存储网络系统：终端和端口共用一个系统，端口按坐标连到终端，同一终端的端口共享一张网。
//!
//! 命令同站点宿主：`<操作> x y z 参数…`。`place x y z [种类 参数…]` 的种类取 `terminal`（缺省）、
//! `converter`、`supply`、`import`、`export`；终端的操作同 [`crate::store`]；端口再有
//! `link 终端x 终端y 终端z`（距离不超过 [`LINK_RANGE`]）与 [`crate::net_port`] 里的设置与 `fill`/`drain`。
//! 端口只在绝对整秒结算，所以结果与推进步长、刷新频率无关；终端拆除时端口自动断开。
//! 全部操作先校验再生效，失败不改状态。

use crate::net_codec::{
    decode_port, encode_port, get_block, get_pos, put_block, put_pos, SAVE_VERSION,
};
use crate::net_port::{Port, PortKind};
use crate::store::{EssenceStore, StoreView, STORE_ID};
use crate::store_codec::Reader;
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
}

/// 谐质存储网络系统。
#[derive(Clone, Debug, Default)]
pub struct EssenceNet {
    terminals: BTreeMap<BlockPos, EssenceStore>,
    ports: BTreeMap<BlockPos, Port>,
    /// 已结算到的整秒时刻。
    settled: u64,
    /// 上一次结算还有谐质在动，或刚收到命令。
    active: bool,
}

fn second(ms: u64) -> u64 {
    ms - ms % 1000
}

impl EssenceNet {
    fn occupied(&self, p: BlockPos) -> bool {
        self.terminals.contains_key(&p) || self.ports.contains_key(&p)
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
                let kind = PortKind::from_key(k).ok_or("未知设备种类")?;
                self.ports.insert(pos, Port::new(kind));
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

    fn dismantle(&mut self, pos: BlockPos) -> Result<Vec<u8>, String> {
        if let Some(t) = self.terminals.get(&pos) {
            let receipt = t.clone().dismantle(None)?;
            self.terminals.remove(&pos);
            for p in self.ports.values_mut().filter(|p| p.link == Some(pos)) {
                p.link = None;
            }
            return Ok(receipt);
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
            _ => {
                if let Some(t) = self.terminals.get_mut(&pos) {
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
                moved |= port.step(t.net_mut());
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
        let mut out = vec![SAVE_VERSION];
        out.extend(self.settled.to_le_bytes());
        out.push(u8::from(self.active));
        out.extend((self.terminals.len() as u32).to_le_bytes());
        for (p, t) in &self.terminals {
            put_pos(&mut out, *p);
            put_block(&mut out, &t.encode());
        }
        out.extend((self.ports.len() as u32).to_le_bytes());
        for (p, v) in &self.ports {
            put_pos(&mut out, *p);
            put_block(&mut out, &encode_port(v));
        }
        out
    }
    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != self.version() {
            return Err("未知存储网络版本".into());
        }
        let mut r = Reader(bytes);
        if r.u8()? != SAVE_VERSION {
            return Err("存档版本不符".into());
        }
        let mut out = Self {
            settled: u64::from_le_bytes(r.take(8)?.try_into().unwrap()),
            active: r.u8()? == 1,
            ..Self::default()
        };
        for _ in 0..r.u32()? {
            let p = get_pos(&mut r)?;
            let t = EssenceStore::decode(&get_block(&mut r)?)?;
            if out.terminals.insert(p, t).is_some() {
                return Err("存档重复占用同一位置".into());
            }
        }
        for _ in 0..r.u32()? {
            let p = get_pos(&mut r)?;
            let port = decode_port(&get_block(&mut r)?)?;
            if out.occupied(p) {
                return Err("存档重复占用同一位置".into());
            }
            if port.link.is_some_and(|l| !out.terminals.contains_key(&l)) {
                return Err("端口连着不存在的终端".into());
            }
            out.ports.insert(p, port);
        }
        if !r.0.is_empty() {
            return Err("存档尾部有多余数据".into());
        }
        Ok(out)
    }
}
