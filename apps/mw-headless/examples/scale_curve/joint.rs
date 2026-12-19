//! 复用长干线工厂，单独统计提交命令时间和累计分配量，摘要核对在采样窗口之外。
use super::{alloc, machines::Trunk};
use mw_mod_machine::MACHINE_ID;
use mw_mod_power::BLOCK_POWER_ID;
use mw_runtime::{CommandError, RawCmd, World};
use std::time::Instant;

struct Case {
    name: &'static str,
    target: &'static str,
    text: &'static str,
    error: Option<&'static str>,
}

const BAD_ORDER: Case = Case {
    name: "machine",
    target: MACHINE_ID,
    text: "order 0 0 2 1 0",
    error: Some("订单批次数必须大于零"),
};

impl Case {
    fn run(&self, world: &mut World, steps: usize, op: &mut u64) {
        let mut times = Vec::with_capacity(steps);
        let mut bytes = 0;
        for i in 0..=2 * steps {
            // 先预热一次，再分别测耗时、分配量。每条命令与上一条间隔一个固定步。
            world.advance(50).unwrap();
            *op += 1;
            let cmd = RawCmd {
                target: self.target.into(),
                player: 2,
                op: *op,
                expected_revision: world.revision(self.target).unwrap(),
                payload: self.text.as_bytes().to_vec(),
            };
            let before = self.error.map(|_| world.digest());
            let result = if i <= steps {
                let start = Instant::now();
                let result = world.submit(cmd);
                let elapsed = start.elapsed();
                if i > 0 {
                    times.push(elapsed.as_nanos() as u64);
                }
                result
            } else {
                alloc::start();
                let result = world.submit(cmd);
                bytes += alloc::stop().bytes;
                result
            };
            if let Some(error) = self.error {
                assert_eq!(result, Err(CommandError::Rejected(error.into())));
                assert_eq!(Some(world.digest()), before);
            } else {
                result.unwrap();
            }
        }
        let stat = mw_bench::stats(&times, None, 0).unwrap();
        println!(
            "{} median_ns={} p99_ns={} bytes_per_command={} digest={:016x}",
            self.name,
            stat.median_ns,
            stat.p99_ns,
            bytes / steps as u64,
            world.digest()
        );
    }
}

/// 一个固定步对照，同一条干线上再测步间的早拒、晚拒和成功。
pub fn measure(n: usize, steps: usize) {
    let mut world = Trunk::build(n).world;
    let mut op = 0;
    println!("machines={n} steps={steps}");
    Case {
        name: "aligned",
        ..BAD_ORDER
    }
    .run(&mut world, steps, &mut op);
    world.advance(25).unwrap();
    for case in [
        BAD_ORDER,
        Case {
            name: "power",
            target: BLOCK_POWER_ID,
            text: "fuel 0 0 0 base:coal -1",
            error: Some("燃料数量无效"),
        },
        Case {
            name: "late",
            target: BLOCK_POWER_ID,
            text: "fuel 0 0 1 base:coal 1",
            error: Some("不能投料"),
        },
        Case {
            name: "accepted",
            target: MACHINE_ID,
            text: "insert 0 0 2 1 1",
            error: None,
        },
    ] {
        case.run(&mut world, steps, &mut op);
    }
}
