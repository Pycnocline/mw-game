//! 随机场景：任意分步、中途存读档结果都一致；每刻的总量不超过算力。
use mw_zone::*;

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

/// 对调度器的一次改动，发生在给定时刻。
fn mutate(s: &mut Scheduler, rng: &mut Rng) {
    let zone = |rng: &mut Rng| ZoneId(rng.below(5) as u32);
    let key = rng.below(40);
    match rng.below(10) {
        0..=4 => {
            let class = [Priority::Protected, Priority::Normal, Priority::Background]
                [rng.below(3) as usize];
            let request = Request {
                key,
                cost: rng.below(20) as u32,
                class,
                slot: rng.below(4) == 0,
            };
            s.submit(zone(rng), request);
        }
        5 => {
            s.release(key);
        }
        6 => {
            s.cancel(key);
        }
        7 => {
            let to = zone(rng);
            s.retarget(key, to);
        }
        8 => {
            let cap = Capacity {
                units: rng.below(12) as u32,
                per_request: 4,
                slots: rng.below(3) as u32,
            };
            let id = zone(rng);
            if rng.below(8) == 0 {
                s.remove_zone(id);
            } else {
                s.set_zone(id, cap);
            }
        }
        _ => {
            let edges = (0..rng.below(6))
                .map(|_| Boundary {
                    a: zone(rng),
                    b: zone(rng),
                    units: rng.below(8) as u32,
                    open: rng.below(4) != 0,
                })
                .collect();
            s.set_boundaries(edges);
        }
    }
}

/// `chunk` 决定两次改动之间分几步推进。返回完成序列和最终字节。
fn play(seed: u64, chunk: &mut dyn FnMut(u64) -> u64, reload: bool) -> (Vec<Done>, Vec<u8>) {
    let mut rng = Rng(seed * 2 + 1);
    let mut s = Scheduler::new();
    let (mut now, mut done) = (0, Vec::new());
    for round in 0..600 {
        for _ in 0..rng.below(4) {
            mutate(&mut s, &mut rng);
        }
        let until = now + rng.below(400);
        while now < until {
            now = until.min(now + chunk(until - now).max(1));
            s.advance(now, &mut done);
        }
        if reload && round % 37 == 0 {
            s = Scheduler::restore(&s.save()).expect("刚存的档");
        }
    }
    (done, s.save())
}

#[test]
fn any_step_split_and_reload_agree() {
    for seed in 0..200 {
        let whole = play(seed, &mut |rest| rest, false);
        let mut n = 0;
        let split = play(
            seed,
            &mut |rest| {
                n += 1;
                1 + n * 17 % rest.clamp(1, 90)
            },
            false,
        );
        assert_eq!(whole, split, "分步 seed {seed}");
        let small = play(seed, &mut |_| 1, false);
        assert_eq!(whole, small, "逐毫秒 seed {seed}");
        assert_eq!(
            whole,
            play(seed, &mut |rest| rest, true),
            "存读 seed {seed}"
        );
    }
}

#[test]
fn a_tick_never_spends_more_than_the_zones_have() {
    for seed in 0..200 {
        let mut rng = Rng(seed * 2 + 1);
        let mut s = Scheduler::new();
        let zones = 4;
        let units: Vec<u32> = (0..zones).map(|_| rng.below(10) as u32).collect();
        for (i, &u) in units.iter().enumerate() {
            let cap = Capacity {
                units: u,
                per_request: 4,
                slots: 8,
            };
            s.set_zone(ZoneId(i as u32), cap);
        }
        let edges = (0..zones - 1)
            .map(|i| Boundary {
                a: ZoneId(i as u32),
                b: ZoneId(i as u32 + 1),
                units: rng.below(8) as u32,
                open: true,
            })
            .collect();
        s.set_boundaries(edges);
        for key in 0..60 {
            let request = Request {
                key,
                cost: 1 + rng.below(9) as u32,
                class: Priority::Normal,
                slot: false,
            };
            s.submit(ZoneId(rng.below(zones as u64) as u32), request);
        }
        let mut done = Vec::new();
        for tick in 1..=200 {
            s.advance(tick * TICK_MS, &mut done);
        }
        let (mut lent, mut borrowed) = (0, 0);
        for i in 0..zones {
            let load = s.load(ZoneId(i as u32)).unwrap();
            assert!(load.used <= load.available, "seed {seed} 分区 {i}");
            lent += load.lent;
            borrowed += load.borrowed;
        }
        assert_eq!(lent, borrowed, "seed {seed}");
        if units.iter().all(|&u| u > 0) {
            assert_eq!(done.len(), 60, "有算力就一定做得完 seed {seed}");
        }
    }
}
