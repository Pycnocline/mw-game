//! 休眠的流体线与逐线轮询逐步对照：共用储罐、首尾相接、外部注液与抽液、
//! 改锁、换线、不规则步长，以及只在自报的事件时刻回调的驱动方式。

use mw_coord::Coord;
use mw_logistics::client::{FluidLink, Shared};
use mw_logistics::fluid::{FluidLine, FluidSegment};
use mw_logistics::links::LinkSet;
use mw_logistics::logistics_x_later::{Actor, Lock, Ports, PORTS};
use mw_logistics::store::Tank;
use mw_logistics::tier::Heat;
use mw_power::PowerClient;
use mw_world::BlockPos;
use std::sync::{Arc, RwLock};

/// 可重复的伪随机数。
struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

const TANKS: usize = 7;

struct Rig {
    set: LinkSet,
    tanks: Vec<Shared<Tank>>,
    ports: Ports,
    now: u64,
}

fn seg(dice: &mut Dice) -> FluidSegment {
    // 含每步不足 1 毫升的慢段，它的余量要好几步才攒够。
    let rate = [7, 19, 20, 33, 400, 1_000][dice.roll(6) as usize];
    let capacity_ml = [1, 30, 500][dice.roll(3) as usize];
    FluidSegment {
        capacity_ml,
        rate_ml_per_s: rate,
    }
}

impl Rig {
    fn new(seed: u64, polling: bool) -> Self {
        let mut dice = Dice(seed);
        let tanks: Vec<_> = (0..TANKS)
            .map(|_| Arc::new(RwLock::new(Tank::new(200 + dice.roll(800) as u32))))
            .collect();
        let mut rig = Self {
            set: LinkSet::default(),
            tanks,
            ports: Ports::default(),
            now: 0,
        };
        for i in 0..TANKS {
            rig.ports.update([i as Coord, 0, 0], None);
        }
        let lines = rig.lines(&mut dice, 0);
        rig.set = if polling {
            LinkSet::polling(Vec::new(), lines)
        } else {
            LinkSet::new(Vec::new(), lines)
        };
        rig
    }

    fn lines(&self, dice: &mut Dice, now: u64) -> Vec<FluidLink> {
        (0..12)
            .map(|_| {
                let a = dice.roll(TANKS as u64) as usize;
                let b = (a + 1 + dice.roll(TANKS as u64 - 1) as usize) % TANKS;
                let segs = (0..1 + dice.roll(4)).map(|_| seg(dice)).collect();
                let mut line = FluidLine::new(segs);
                let mut state = line.capture();
                state.now_ms = now;
                line.restore(state).unwrap();
                if dice.roll(6) == 0 {
                    line.rating = Heat::Ambient;
                    line.source_heat = Heat::Hot;
                }
                let permit = |t: usize| {
                    let at = BlockPos::new(t as Coord, 0, 0);
                    self.ports.connect(at, BlockPos::new(t as Coord, 1, 0))
                };
                line.bind_ports(permit(a), permit(b));
                FluidLink {
                    line,
                    src: self.tanks[a].clone(),
                    dst: self.tanks[b].clone(),
                }
            })
            .collect()
    }

    fn disturb(&mut self, dice: &mut Dice) {
        let t = dice.roll(TANKS as u64) as usize;
        let ml = 1 + dice.roll(600) as u32;
        match dice.roll(12) {
            0..=3 => {
                let _ = self.tanks[t]
                    .write()
                    .unwrap()
                    .fill(1 + dice.roll(8) as u32 / 7, ml);
            }
            4..=6 => {
                self.tanks[t].write().unwrap().drain(ml);
            }
            7 => {
                self.tanks[t].write().unwrap().restore(None);
            }
            8 => {
                let mut lock = Lock::new(1);
                if dice.roll(2) == 0 {
                    for id in 1..=PORTS {
                        lock.grant(1, Actor::Device(id));
                    }
                }
                self.ports.update([t as Coord, 0, 0], Some(&lock));
            }
            9 => self.ports.update([t as Coord, 0, 0], None),
            10 if dice.roll(6) == 0 => {
                // 重建时多数旧线带着状态搬进新表，次序会变。
                let mut fresh = self.lines(dice, self.now);
                let (_, old) = self.set.replace(Vec::new(), Vec::new());
                fresh.truncate(3);
                fresh.extend(old.into_iter().skip(4));
                self.set.replace(Vec::new(), fresh);
            }
            _ => {}
        }
    }

    fn run_to(&mut self, now: u64) {
        self.set.deliver(now);
        self.set.step(now, &[]);
        self.now = now;
    }

    /// 只在自己报告的事件时刻回调。
    fn drive_to(&mut self, target: u64) {
        while let Some(t) = self.set.next_event_ms(self.now).filter(|&t| t < target) {
            assert!(t > self.now);
            self.run_to(t);
        }
        self.run_to(target);
    }

    fn contents(&self) -> Vec<Option<(u32, u32)>> {
        self.tanks
            .iter()
            .map(|t| t.read().unwrap().contents())
            .collect()
    }

    fn volumes(&self) -> Vec<Vec<u32>> {
        let lines = self.set.fluids.iter();
        lines.map(|l| l.line.volumes().to_vec()).collect()
    }
}

fn compare(seed: u64, by_events: bool) {
    let (mut fast, mut slow) = (Rig::new(seed, false), Rig::new(seed, true));
    let mut steps = Dice(seed ^ 0x9e37_79b9);
    let mut now = 0;
    for n in 0..400 {
        for _ in 0..steps.roll(3) {
            let roll = steps.roll(u64::MAX - 1) + 1;
            fast.disturb(&mut Dice(roll));
            slow.disturb(&mut Dice(roll));
        }
        assert_eq!(fast.contents(), slow.contents(), "{seed}/{n} 扰动");
        let gap = [0, 1, 17, 50, 50, 50, 63, 100, 487, 6_000];
        now += gap[steps.roll(gap.len() as u64) as usize];
        if by_events {
            fast.drive_to(now);
            slow.drive_to(now);
        } else {
            // 对照组报告的每个时刻两边都回调，另插入无关时刻。
            while slow.now < now {
                let next = slow.set.next_event_ms(slow.now).unwrap_or(now).min(now);
                for t in [slow.now + steps.roll(next - slow.now + 1), next] {
                    fast.run_to(t);
                    slow.run_to(t);
                }
            }
        }
        assert_eq!(fast.contents(), slow.contents(), "{seed}/{n} 储罐");
        assert_eq!(fast.volumes(), slow.volumes(), "{seed}/{n} 管内");
        if steps.roll(5) == 0 {
            fast.set.materialize();
            for (i, (a, b)) in fast.set.fluids.iter().zip(&slow.set.fluids).enumerate() {
                assert_eq!(a.line.capture(), b.line.capture(), "{seed}/{n} 线 {i}");
                assert_eq!(a.line.blocked, b.line.blocked, "{seed}/{n} 线 {i}");
            }
        }
    }
}

/// 种子分给几条线程，缩短等待。
fn compare_all(by_events: bool) {
    std::thread::scope(|s| {
        for part in 0..4 {
            s.spawn(move || (1..=25).for_each(|i| compare(i * 4 + part, by_events)));
        }
    });
}

#[test]
fn sleeping_lines_match_polling_under_the_same_callbacks() {
    compare_all(false);
}

#[test]
fn sleeping_lines_match_polling_when_each_drives_itself() {
    compare_all(true);
}

#[test]
fn stuck_and_idle_lines_report_no_event() {
    let tank = |cap, ml| {
        let mut t = Tank::new(cap);
        t.restore((ml > 0).then_some((1, ml)));
        Arc::new(RwLock::new(t))
    };
    let (full, sink, empty) = (tank(5_000, 5_000), tank(100, 100), tank(100, 0));
    let line = |src: &Shared<Tank>, dst: &Shared<Tank>| FluidLink {
        line: FluidLine::new(vec![FluidSegment::tier(0); 3]),
        src: src.clone(),
        dst: dst.clone(),
    };
    let mut set = LinkSet::new(Vec::new(), vec![line(&full, &sink), line(&empty, &sink)]);
    set.deliver(0);
    let mut now = 0;
    while let Some(t) = set.next_event_ms(now) {
        now = t;
        set.deliver(now);
        assert!(now < 60_000, "堵住的线没有休眠");
    }
    // 下游腾出空间后，下一个边界就继续交付。
    sink.write().unwrap().drain(60);
    let next = set.next_event_ms(now).expect("腾空后要醒来");
    assert_eq!(next, now + 50);
    set.deliver(next);
    assert_eq!(sink.read().unwrap().amount(), 90);
}

/// 改锁、拆箱和服务端镜像的换箱都要叫醒睡着的线。
#[test]
fn every_permission_change_wakes_a_sleeping_line() {
    let (a, b) = (BlockPos::new(0, 0, 0), BlockPos::new(0, 1, 0));
    for mirror in [false, true] {
        let owner = Ports::default();
        owner.update([0; 3], None);
        let ports = if mirror {
            owner.for_mirror()
        } else {
            owner.clone()
        };
        let tank = |ml: u32| {
            let mut t = Tank::new(100_000);
            t.restore((ml > 0).then_some((1, ml)));
            Arc::new(RwLock::new(t))
        };
        let (src, dst) = (tank(50_000), tank(0));
        let mut line = FluidLine::new(vec![FluidSegment::tier(0)]);
        line.bind_ports(ports.connect(a, b), None);
        let link = FluidLink {
            line,
            src,
            dst: dst.clone(),
        };
        let mut set = LinkSet::new(Vec::new(), vec![link]);
        let mut now = 0;
        let mut run = |set: &mut LinkSet| {
            let before = dst.read().unwrap().amount();
            for _ in 0..60 {
                now += 50;
                set.deliver(now);
            }
            dst.read().unwrap().amount() - before
        };
        assert!(run(&mut set) > 0);
        owner.update([0; 3], Some(&Lock::new(1)));
        run(&mut set);
        assert_eq!((run(&mut set), set.next_event_ms(0)), (0, None), "锁上");
        owner.update([0; 3], None);
        assert!(run(&mut set) > 0, "开锁后要恢复");
        owner.remove([0; 3]);
        run(&mut set);
        assert_eq!((run(&mut set), set.next_event_ms(0)), (0, None), "拆箱");
        if mirror {
            // 镜像留在原位，新箱放下就恢复。
            owner.update([0; 3], None);
            assert!(run(&mut set) > 0, "换箱后要恢复");
        }
    }
}
