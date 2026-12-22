//! 轮流开工：分页排产与逐事件推进逐台一致，含档位、等待时长、流量和外接用电器。
use super::super::*;

/// 固定种子的小随机数，失败时可按种子重放。
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

struct Lamp(u64);

impl PowerClient for Lamp {
    fn requests(&self, now: u64) -> Vec<LoadReq> {
        let count = 1 + now / self.0 % 3;
        (0..count)
            .map(|i| LoadReq {
                id: usize::MAX,
                port: port(0, 9_000 + i as u32),
                min_tier: 0,
                demand: 7,
            })
            .collect()
    }

    fn next_event_ms(&self, now: u64) -> Option<u64> {
        Some((now / self.0 + 1) * self.0)
    }

    fn step(&mut self, _: u64, _: &[Power]) {}
}

fn policy(id: usize, m: &Machine) -> Option<(Recipe, u64)> {
    (m.input.count(ORE) >= 100).then(|| {
        let mut r = stamp();
        r.modes[0].duration_ms = 30 + id as u64 % 5 * 10;
        r.modes[0].power = 10 + id as u64 % 3 * 5;
        (r, 1 + id as u64 % 2)
    })
}

fn line(seed: u64, n: usize, lamp: bool) -> Factory {
    let mut rng = Rng(seed);
    let mut f = factory(200);
    f.plant.set_fair_turns(true);
    for i in 0..n {
        let mut m = machine(3, 1 + rng.below(3) as usize, i as u32, 1_000_000);
        // 有的机器没料，有的只够几批，其余一直有活。
        m.input.insert(ORE, [0, 300, 90_000][rng.below(3) as usize]);
        f.plant.add_machine(m);
    }
    if lamp {
        f.plant.add_client(Box::new(Lamp(70)));
    }
    f
}

/// 一次玩家改动，两边都做。
fn edit(f: &mut Factory, kind: u64, id: usize, value: u64) {
    match kind {
        0 | 1 => f.plant.grid_mut().set_free_output(0, value * 40),
        2 => {
            let class = [
                PowerClass::Protected,
                PowerClass::Normal,
                PowerClass::Background,
            ][value as usize % 3];
            f.plant.machine_mut(id).set_power_class(class);
        }
        3 => {
            f.plant.machine_mut(id).input.insert(ORE, 200);
        }
        4 => {
            let state = f.plant.machine_state(id);
            let mut m = f.plant.machine_mut(id);
            m.restore(state);
            // 读档后料被取空：不再有申请，但队伍记录还在，要照样清掉。
            if value % 2 == 0 {
                let left = m.input.count(ORE);
                m.input.extract(ORE, left);
            }
        }
        _ => {}
    }
}

fn run(seed: u64, n: usize, lamp: bool) -> (u32, usize) {
    let selector: Arc<OrderSelector> = Arc::new(policy);
    let (mut reference, mut live) = (line(seed, n, lamp), line(seed, n, lamp));
    let mut rng = Rng(seed ^ 0x9e37_79b9);
    let (mut now, mut queued) = (0, 0);
    for _ in 0..60 {
        let (kind, id, value) = (rng.below(8), rng.below(n as u64) as usize, rng.below(8));
        edit(&mut reference, kind, id, value);
        edit(&mut live, kind, id, value);
        now += rng.below(45);
        reference.tick_with_orders(now, policy).unwrap();
        live.tick_indexed(now, &Reverse, &selector, |_| {}).unwrap();
        for i in 0..n {
            assert_eq!(
                *reference.plant.machine(i),
                *live.plant.machine(i),
                "seed {seed} machine {i} at {now}"
            );
        }
        assert_eq!(
            reference.plant.flows(),
            live.plant.flows(),
            "seed {seed} at {now}"
        );
        queued += (0..n)
            .filter(|&i| live.plant.machine(i).power_turn().waited_ms.is_some())
            .count();
    }
    let made = (0..n)
        .map(|i| live.plant.machine(i).output.count(PLATE))
        .sum();
    (made, queued)
}

#[test]
fn queues_match_the_event_driver_under_random_edits_and_cuts() {
    let (mut made, mut queued) = (0, 0);
    for seed in 1..=120 {
        let (m, q) = run(seed, 24, seed % 2 == 0);
        made += m;
        queued += q;
    }
    assert!(made > 0 && queued > 0, "场景要真的有产出也有排队");
}

#[test]
fn queues_across_several_pages_match_the_event_driver() {
    for seed in [7, 8] {
        let (made, queued) = run(seed, 600, seed == 8);
        assert!(made > 0 && queued > 0);
    }
}

#[test]
fn a_waiter_moves_ahead_of_one_blocked_by_its_port_once_time_passes() {
    let selector: Arc<OrderSelector> = Arc::new(|_, _| None);
    let [mut reference, mut live] = std::array::from_fn(|_| {
        let mut f = factory(0);
        f.plant.set_fair_turns(true);
        for i in 0..2 {
            let mut m = machine(3, 1, i, 1_000);
            m.input.insert(ORE, 100);
            let mut r = stamp();
            if i == 0 {
                // 端口过不了这么大的功率，等电也没用，不进队。
                r.modes[0].power = 100_000;
            }
            m.set_order(r, 1, 0).unwrap();
            f.plant.add_machine(m);
        }
        f
    });
    for t in [0, 0, 5, 5, 9] {
        reference.tick_with_orders(t, |_, _| None).unwrap();
        live.tick_indexed(t, &Reverse, &selector, |_| {}).unwrap();
        // 不用 `same`：它取裸句柄，会让这一页每次都重查，测不到沿用旧结果的情形。
        assert_eq!(reference.plant.flows(), live.plant.flows(), "at {t}");
        for i in 0..2 {
            assert_eq!(*reference.plant.machine(i), *live.plant.machine(i));
        }
    }
    let waits: Vec<_> = live.plant.flows().loads.iter().map(|l| l.wait).collect();
    assert_eq!(waits, [Wait::SourceShort, Wait::PortLimit]);
}
