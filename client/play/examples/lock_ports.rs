//! 比较相同授权结果下，每次查坐标和预接入权限位的成本。只测检查，不含管线搬运。
//! cd client && cargo run --locked --release -p mw-play --features factory --example lock_ports
#[cfg(feature = "factory")]
mod bench {
    use mw_logistics::logistics_x_later::{Actor, Lock, Ports};
    use mw_world::BlockPos;
    use std::{collections::BTreeMap, hint::black_box, time::Instant};

    fn median(mut read: impl FnMut(usize) -> bool, n: usize) -> u128 {
        let mut times = [0; 7];
        for elapsed in &mut times {
            let start = Instant::now();
            let mut allowed = 0;
            for _ in 0..64 {
                for i in 0..n {
                    allowed += usize::from(read(black_box(i)));
                }
            }
            *elapsed = start.elapsed().as_nanos();
            assert_eq!(allowed, n * 32);
        }
        times.sort_unstable();
        times[3] / 64
    }

    pub(super) fn run() {
        let ports = Ports::default();
        let mut locks = BTreeMap::new();
        let mut links = Vec::new();
        for x in 0..4096 {
            let mut lock = Lock::new(1);
            if x % 2 == 0 {
                lock.grant(1, Actor::Device(1));
            }
            let pos = [x, 65, 0];
            ports.update(pos, Some(&lock));
            locks.insert(pos, lock);
            links.push(
                ports
                    .connect(BlockPos::new(x, 65, 0), BlockPos::new(x + 1, 65, 0))
                    .unwrap(),
            );
        }
        let lookup = median(
            |i| locks[&[i as i32, 65, 0]].allows(Actor::Device(1)),
            links.len(),
        );
        let bound = median(|i| links[i].allows(), links.len());
        println!("4096 次设备授权检查的中位耗时，逐次查表 {lookup} ns，已连接 {bound} ns");
    }
}
fn main() {
    #[cfg(feature = "factory")]
    bench::run();
    #[cfg(not(feature = "factory"))]
    eprintln!("请启用 factory 玩法包");
}
