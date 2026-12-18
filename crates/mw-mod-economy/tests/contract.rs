//! 工分、奖励袋与奖杯接线模块（mw-mod-economy）契约测试。

use mw_mod_economy::{
    BagIssued, BagOpened, EconomyModule, EconomySnapshot, EconomySystem, ExchangeBought,
    TrophyAwarded, ECONOMY_ID,
};
use mw_runtime::{
    BuildError, Builder, Context, Module, ModuleSet, RawCmd, Stage, System, Wake, World,
    WorldConfig,
};
use std::sync::{Arc, Mutex};

fn cfg(threads: usize) -> WorldConfig {
    WorldConfig {
        seed: 61,
        tick_ms: 50,
        threads,
    }
}

fn cmd(op: u64, expected_revision: u64, text: &str) -> RawCmd {
    RawCmd {
        target: ECONOMY_ID.into(),
        // 管理命令由受信宿主签发，购买和开袋由玩家自己发起。
        player: u64::from(text.starts_with("buy ") || text.starts_with("bag_open ")),
        op,
        expected_revision,
        payload: text.as_bytes().to_vec(),
    }
}

#[derive(Clone, Default)]
struct EcoObs {
    bought: Arc<Mutex<Vec<ExchangeBought>>>,
    issued: Arc<Mutex<Vec<BagIssued>>>,
    opened: Arc<Mutex<Vec<BagOpened>>>,
    trophies: Arc<Mutex<Vec<TrophyAwarded>>>,
}

impl System for EcoObs {
    type Snapshot = usize;
    fn name(&self) -> &'static str {
        "base:eco_obs"
    }
    fn stage(&self) -> Stage {
        Stage::Snapshot
    }
    fn first_wake(&self) -> Wake {
        Wake::EveryTick
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let mut any = false;
        let mut b = self.bought.lock().unwrap();
        for (_, ev) in ctx.events::<ExchangeBought>() {
            if !b.contains(ev) {
                b.push(ev.clone());
                any = true;
            }
        }
        drop(b);
        let mut i = self.issued.lock().unwrap();
        for (_, ev) in ctx.events::<BagIssued>() {
            if !i.contains(ev) {
                i.push(*ev);
                any = true;
            }
        }
        drop(i);
        let mut o = self.opened.lock().unwrap();
        for (_, ev) in ctx.events::<BagOpened>() {
            if !o.contains(ev) {
                o.push(ev.clone());
                any = true;
            }
        }
        drop(o);
        let mut t = self.trophies.lock().unwrap();
        for (_, ev) in ctx.events::<TrophyAwarded>() {
            if !t.contains(ev) {
                t.push(ev.clone());
                any = true;
            }
        }
        drop(t);
        if any {
            ctx.changed();
        }
        Wake::EveryTick
    }
    fn snapshot(&self) -> usize {
        self.bought.lock().unwrap().len()
            + self.issued.lock().unwrap().len()
            + self.opened.lock().unwrap().len()
            + self.trophies.lock().unwrap().len()
    }
    fn save(&self) -> Vec<u8> {
        vec![]
    }
    fn restore(&self, _: u32, _: &[u8]) -> Result<Self, String> {
        Ok(Self::default())
    }
}

struct ObsMod(EcoObs);

impl Module for ObsMod {
    fn id(&self) -> &'static str {
        "base:eco_obs"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(self.0.clone())
    }
}

fn snap(w: &World) -> &EconomySnapshot {
    w.snapshot::<EconomySnapshot>().unwrap().1
}

#[test]
fn exchange_bags_trophies_events_and_idle() {
    let obs = EcoObs::default();
    let mut set = ModuleSet::new();
    set.add(EconomyModule).add(ObsMod(obs.clone()));
    let mut w = set.build(cfg(1)).unwrap();

    // 发放普通/加星工分并设置阶段至 2（wire 在 stage=1 下解锁为可购，每日限购 2 次）。
    let mut rev = w.submit(cmd(1, 0, "reward 1 0")).unwrap().revision;
    let r2 = w.submit(cmd(2, rev, "reward 1 1")).unwrap();
    assert_eq!(u64::from_le_bytes(r2.output.try_into().unwrap()), 6);
    let r3 = w.submit(cmd(3, r2.revision, "reward 1 1")).unwrap();
    assert_eq!(u64::from_le_bytes(r3.output.try_into().unwrap()), 11);
    rev = w
        .submit(cmd(4, r3.revision, "stage_set 1 2"))
        .unwrap()
        .revision;

    let buy1 = w.submit(cmd(5, rev, "buy 1 wire 2")).unwrap();
    assert_eq!(u32::from_le_bytes(buy1.output.try_into().unwrap()), 64);
    assert!(w.submit(cmd(6, buy1.revision, "buy 1 wire 1")).is_err());

    rev = w
        .submit(cmd(7, buy1.revision, "day_set 1"))
        .unwrap()
        .revision;
    let buy2 = w.submit(cmd(8, rev, "buy 1 wire 1")).unwrap();
    assert_eq!(u32::from_le_bytes(buy2.output.try_into().unwrap()), 32);

    // 发放奖励袋并核对空位不足拒绝、首次开启入库及防重复发奖。
    let iss = w
        .submit(cmd(9, buy2.revision, "bag_issue 500 1 1"))
        .unwrap();
    assert_eq!(u64::from_le_bytes(iss.output.try_into().unwrap()), 0);
    assert!(w.submit(cmd(10, iss.revision, "bag_open 1 1 0 0")).is_err());
    let op1 = w.submit(cmd(11, iss.revision, "bag_open 1 1 0 1")).unwrap();
    assert_eq!(u32::from_le_bytes(op1.output.try_into().unwrap()), 1);
    let op_dup = w.submit(cmd(12, op1.revision, "bag_open 1 1 0 1")).unwrap();
    assert_eq!(u32::from_le_bytes(op_dup.output.try_into().unwrap()), 0);

    rev = w
        .submit(cmd(13, op_dup.revision, "milestone first_boiler 900 1"))
        .unwrap()
        .revision;
    assert!(w
        .submit(cmd(14, rev, "milestone first_boiler 901 1"))
        .is_err());

    w.step().unwrap();
    assert_eq!(w.dropped_events(), 0);
    let s = snap(&w);
    assert_eq!(s.total_coins, 2);
    assert_eq!(s.total_bought, 96);
    assert_eq!(s.total_bags_issued, 1);
    assert_eq!(s.total_bags_opened, 1);
    assert_eq!(s.trophy_count, 1);
    assert_eq!(obs.bought.lock().unwrap().len(), 2);
    assert_eq!(obs.issued.lock().unwrap().len(), 1);
    assert_eq!(obs.opened.lock().unwrap().len(), 1);
    assert_eq!(obs.trophies.lock().unwrap().len(), 1);

    let mut plain = ModuleSet::new();
    plain.add(EconomyModule);
    let mut idle_w = plain.build(cfg(1)).unwrap();
    assert_eq!(idle_w.step().unwrap().systems_run, 0);
    let _ = idle_w.submit(cmd(1, 0, "reward 1 1")).unwrap();
    assert_eq!(idle_w.step().unwrap().systems_run, 1);
    assert_eq!(idle_w.step().unwrap().systems_run, 0);
}

fn drive(threads: usize, segmented: bool) -> (u64, EconomySnapshot) {
    let mut set = ModuleSet::new();
    set.add(EconomyModule);
    let mut w = set.build(cfg(threads)).unwrap();
    let mut rev = w.submit(cmd(1, 0, "reward 1 1")).unwrap().revision;
    rev = w.submit(cmd(2, rev, "reward 1 1")).unwrap().revision;
    rev = w.submit(cmd(3, rev, "stage_set 1 2")).unwrap().revision;
    rev = w.submit(cmd(4, rev, "buy 1 wire 1")).unwrap().revision;
    rev = w.submit(cmd(5, rev, "bag_issue 100 1 2")).unwrap().revision;
    rev = w.submit(cmd(6, rev, "bag_open 1 2 0 1")).unwrap().revision;
    let _ = w.submit(cmd(7, rev, "milestone stage_two 200 1")).unwrap();
    if segmented {
        for _ in 0..10 {
            w.step().unwrap();
        }
    } else {
        w.advance(500).unwrap();
    }
    (w.digest(), snap(&w).clone())
}

#[test]
fn determinism_idempotency_and_validation() {
    let (d1, s1) = drive(1, false);
    for th in [2, 4, 8] {
        assert_eq!(drive(th, true), (d1, s1.clone()));
        assert_eq!(drive(th, false), (d1, s1.clone()));
    }

    let mut set = ModuleSet::new();
    set.add(EconomyModule);
    let mut w = set.build(cfg(1)).unwrap();
    let first = w.submit(cmd(1, 0, "reward 1 1")).unwrap();
    let replay = w.submit(cmd(1, 0, "reward 1 1")).unwrap();
    assert_eq!(first, replay);
    assert!(w.submit(cmd(1, 0, "reward 1 0")).is_err());

    let rev = first.revision;
    assert!(w.submit(cmd(2, rev, "")).is_err());
    assert!(w.submit(cmd(3, rev, "unknown 1")).is_err());
    assert!(w.submit(cmd(4, rev, "reward 1 2")).is_err());
    assert!(w.submit(cmd(5, rev, "bag_issue 1 1 9")).is_err());
    assert!(w.submit(cmd(6, rev, "buy 1 wire 0")).is_err());
}

#[test]
fn save_restore_and_disable_module() {
    let mut sys = EconomySystem::empty();
    sys.command(0, b"reward 1 1").unwrap();
    sys.command(0, b"stage_set 1 2").unwrap();
    sys.command(0, b"buy 1 wire 1").unwrap();
    sys.command(0, b"bag_issue 11 1 1").unwrap();
    sys.command(0, b"bag_open 1 1 0 1").unwrap();
    sys.command(0, b"milestone starter 22 1").unwrap();
    let saved = sys.save();
    let restored = sys.restore(1, &saved).unwrap();
    assert_eq!(restored.save(), saved);
    assert!(sys.restore(2, &saved).is_err());
    assert!(sys.restore(1, &[0xFA, 0xCE]).is_err());

    let mut trimmed = ModuleSet::new();
    trimmed
        .add(EconomyModule)
        .add(ObsMod(EcoObs::default()))
        .disable(ECONOMY_ID);
    let mut dw = trimmed.build(cfg(1)).unwrap();
    dw.advance(200).unwrap();
    assert!(dw.snapshot::<EconomySnapshot>().is_none());
    assert_eq!(*dw.snapshot::<usize>().unwrap().1, 0);
}
