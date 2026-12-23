//! 催化熔炉接电网：在制批次越多功率越大（配方功率 × 模式倍数 × 在制批数），满额拿到才推进。
//! 没有在制批次时（只在等再生或空闲）不需要电，再生照常进行。

use crate::bytes::{R, W};
use mw_endgame::catalyst::{Blocked, Forge, Mode, Saved};
use mw_endgame::catalyst_focus::{Focus, BUILD_MS, GRACE_MS, LONG_GRACE_MS};
use mw_endgame::catalyst_milestones::{Node, Nodes};
use mw_power::{LoadReq, Port, Power, PowerClient};

#[derive(Clone)]
pub struct CatalystUnit {
    port: Port,
    forge: Forge,
    /// 一批在常规模式下的功率，单位每秒。
    recipe_power: Power,
    now: u64,
    held: bool,
    spent_milli: u64,
    focus: Focus,
    nodes: Nodes,
}

impl CatalystUnit {
    pub fn new(port: Port, forge: Forge, recipe_power: Power) -> Self {
        Self {
            port,
            forge,
            recipe_power,
            now: 0,
            held: false,
            spent_milli: 0,
            focus: Focus::default(),
            nodes: Nodes::default(),
        }
    }

    pub fn forge(&self) -> &Forge {
        &self.forge
    }

    /// 下订单（总批数）。已有批在等或在制时累加。
    pub fn order(&mut self, batches: u32) {
        self.forge.waiting += batches;
        self.forge.mode = self.next_mode();
        self.apply_nodes();
        self.settle();
    }

    pub fn nodes(&self) -> Nodes {
        self.nodes
    }

    /// 点上或退掉一个节点，下一批起生效；点数不够返回假。
    pub fn toggle_node(&mut self, node: Node) -> bool {
        let (done, fed) = (u64::from(self.forge.done), self.forge.consumed_ml);
        let ok = self.nodes.toggle(node, done, fed);
        self.apply_nodes();
        ok
    }

    fn apply_nodes(&mut self) {
        self.forge.thrift = self.nodes.has(Node::Thrift);
        self.forge.batch_ms = if self.nodes.has(Node::Fast) {
            16_000
        } else {
            20_000
        };
    }

    /// 从外面的催化液口灌进炉内，毫升。
    pub fn add_catalyst(&mut self, ml: u64) {
        self.forge.catalyst_ml += ml;
    }

    /// 搬走炉内残液，毫升。
    pub fn take_residue(&mut self, ml: u64) {
        self.forge.residue_ml = self.forge.residue_ml.saturating_sub(ml);
    }

    /// 装上或拆掉汇聚阵列。拆掉后下一批回到常规。
    pub fn set_array(&mut self, present: bool) {
        self.forge.converge_array = present;
        if !present {
            self.focus = Focus::default();
        }
    }

    /// 现在的汇聚度，千分之几。
    pub fn focus_permille(&self) -> u16 {
        self.focus.permille()
    }

    /// 下一批按当前汇聚度开工。在制批次的催化液与返还开工时已定，不受影响。
    pub fn next_mode(&self) -> Mode {
        if !self.forge.converge_array {
            Mode::Normal
        } else {
            Mode::Focus(self.focus.permille())
        }
    }

    /// 下一批要的催化液与返还的残液，毫升。
    pub fn next_batch_ml(&self) -> (u64, u64) {
        let mut forge = self.forge.clone();
        forge.mode = self.next_mode();
        forge.batch_ml()
    }

    pub fn blocked(&self) -> Option<Blocked> {
        self.forge.blocked()
    }

    pub fn spent_milli(&self) -> u64 {
        self.spent_milli
    }

    /// 在制批数乘以功率的当前需求，每秒。
    pub fn demand(&self) -> Power {
        let factor = 1_000 + self.forge.mode.permille();
        let tenths = if self.nodes.has(Node::Power) { 9 } else { 10 };
        self.recipe_power * factor / 1_000 * tenths / 10 * self.forge.in_flight() as u64
    }

    fn settle(&mut self) {
        // 空推进 0 毫秒让炉子补批。
        self.forge.advance(0);
    }

    fn advance_to(&mut self, now: u64) {
        let dt = now.saturating_sub(self.now);
        self.now = now.max(self.now);
        if dt == 0 {
            return;
        }
        let grace = if self.nodes.has(Node::Hold) {
            LONG_GRACE_MS
        } else {
            GRACE_MS
        };
        if self.forge.in_flight() == 0 {
            self.focus.rest_after(dt, grace);
            self.forge.advance(dt);
        } else if self.held {
            self.spent_milli += self.demand() * dt;
            if self.forge.converge_array {
                // 攒满之后的那一段记进满汇聚时长。
                let speed = if self.nodes.has(Node::Build) { 2 } else { 1 };
                let short = (BUILD_MS - self.focus.charge_ms.min(BUILD_MS)).div_ceil(speed);
                self.nodes.full_ms += dt.saturating_sub(short);
                self.focus.run(dt * speed);
            }
            self.forge.advance(dt);
        } else {
            self.focus.rest_after(dt, grace);
        }
    }

    pub fn snapshot(&self) -> Vec<u8> {
        let f = self.forge.save();
        let mut w = W::default();
        let mode = match f.mode {
            Mode::Normal => u32::MAX,
            Mode::Converge => u32::MAX - 1,
            Mode::Focus(p) => u32::from(p),
        };
        w.u32(mode)
            .u64(f.catalyst_ml)
            .u64(f.residue_ml)
            .u32(f.waiting);
        w.u64(f.regen_acc)
            .u64(f.clock_ms)
            .u32(f.done)
            .u64(f.consumed_ml);
        w.u64(self.focus.charge_ms).u64(self.focus.idle_ms);
        w.u64(self.nodes.full_ms).u32(u32::from(self.nodes.picked));
        w.u64(self.spent_milli).u32(f.running.len() as u32);
        for (ms, ml) in &f.running {
            w.u32(*ms).u64(*ml);
        }
        w.0
    }

    pub fn restore(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut r = R(bytes);
        let mut s = Saved {
            mode: match r.u32()? {
                u32::MAX => Mode::Normal,
                v if v == u32::MAX - 1 => Mode::Converge,
                v => Mode::Focus(u16::try_from(v).map_err(|_| "催化模式超限")?),
            },
            ..Saved::default()
        };
        (s.catalyst_ml, s.residue_ml, s.waiting) = (r.u64()?, r.u64()?, r.u32()?);
        (s.regen_acc, s.clock_ms, s.done, s.consumed_ml) = (r.u64()?, r.u64()?, r.u32()?, r.u64()?);
        let focus = Focus {
            charge_ms: r.u64()?,
            idle_ms: r.u64()?,
        };
        let nodes = Nodes {
            full_ms: r.u64()?,
            picked: u8::try_from(r.u32()?).map_err(|_| "催化节点超限")?,
        };
        let spent = r.u64()?;
        let n = r.u32()? as usize;
        s.running = (0..n)
            .map(|_| Ok((r.u32()?, r.u64()?)))
            .collect::<Result<_, String>>()?;
        r.end()?;
        if s.mode.permille() > 0 && !self.forge.converge_array {
            return Err("没有汇聚阵列却存了汇聚模式".into());
        }
        self.forge.load(&s);
        self.spent_milli = spent;
        self.focus = focus;
        self.nodes = nodes;
        self.apply_nodes();
        self.held = false;
        Ok(())
    }
}

impl PowerClient for CatalystUnit {
    fn requests(&self, now_ms: u64) -> Vec<LoadReq> {
        let mut at = self.clone();
        at.advance_to(now_ms);
        if at.forge.in_flight() == 0 {
            return Vec::new();
        }
        vec![LoadReq {
            id: 0,
            port: self.port,
            min_tier: 0,
            demand: at.demand(),
        }]
    }

    fn next_event_ms(&self, now_ms: u64) -> Option<u64> {
        let mut at = self.clone();
        at.advance_to(now_ms);
        at.forge.next_event_ms().map(|d| now_ms + d)
    }

    fn step(&mut self, now_ms: u64, granted: &[Power]) {
        self.advance_to(now_ms);
        let need = self.demand();
        self.held = need > 0 && granted.first().is_some_and(|g| *g >= need);
    }
}
