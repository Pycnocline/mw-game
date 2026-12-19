//! 固定步与步间拒绝同一组命令时应给出相同原因，电量和进度只随成功提交改变。
use super::{machine, pair};
use mw_mod_machine::{MachineSnapshot, MACHINE_ID as M};
use mw_mod_power::{BlockPowerModule, PowerReading, BLOCK_POWER_ID as P};
use mw_runtime::{CommandError, ModuleSet, RawCmd, World, WorldConfig};
use mw_world::BlockPos;

fn request(w: &World, op: u64, target: &str, payload: &[u8]) -> RawCmd {
    RawCmd {
        player: 1,
        op,
        expected_revision: w.revision(target).unwrap(),
        target: target.into(),
        payload: payload.to_vec(),
    }
}

fn setup(threads: usize) -> World {
    let mut set = ModuleSet::new();
    set.add(machine().wired()).add(BlockPowerModule);
    pair(&mut set);
    let mut w = set
        .build(WorldConfig {
            threads,
            ..Default::default()
        })
        .unwrap();
    for (i, (target, text)) in [
        (P, "place 0 0 0 base:generator"),
        (P, "fuel 0 0 0 base:coal 1"),
        (P, "place 1 0 0 base:cable"),
        (M, "place_machine 2 0 0 1 1 64"),
        (M, "insert 2 0 0 1 2"),
        (M, "order 2 0 0 1 1"),
    ]
    .into_iter()
    .enumerate()
    {
        w.submit(request(&w, i as u64 + 1, target, text.as_bytes()))
            .unwrap();
    }
    w
}

fn rejected(w: &mut World) {
    let bad: &[(&str, &[u8], &str)] = &[
        (M, &[255], "加工命令须为 UTF-8"),
        (M, b"order 2 0 0 1 0", "订单批次数必须大于零"),
        (M, b"insert 2 0 0 1 1 more", "命令包含多余参数"),
        (P, &[255], "电力命令编码"),
        (P, b"fuel - 0 0 base:coal 1", "坐标无效"),
        (P, b"fuel 0 0 0 missing -1", "未知燃料"),
        (P, b"fuel 0 0 0 base:coal -1", "燃料数量无效"),
        (P, b"place 0 0 0 base:cable extra", "不支持的方块电网命令"),
        (P, b"remove 0 0", "缺少操作和坐标"),
        (P, b"place 2 0 0 base:cable", "机组与电网设备不能占同一格"),
        // 语法合法，联合结算后仍然不能在电缆处投煤。
        (P, b"fuel 1 0 0 base:coal 1", "不能投料"),
        (M, b"insert 4 0 0 1 1", "该位置没有机器"),
    ];
    let state = |w: &World| {
        let (mr, m) = w.snapshot::<MachineSnapshot>().unwrap();
        let (pr, p) = w.snapshot::<PowerReading>().unwrap();
        (
            w.digest(),
            w.next_wake_ms(),
            (mr, m.clone()),
            (pr, p.clone()),
        )
    };
    let before = state(w);
    for &(target, payload, error) in bad {
        let cmd = request(w, 7, target, payload);
        assert_eq!(w.submit(cmd), Err(CommandError::Rejected(error.into())));
        assert_eq!(before, state(w));
    }
}

fn replay(threads: usize, segments: &[u64]) -> Vec<u64> {
    let mut w = setup(threads);
    rejected(&mut w);
    for &ms in segments {
        w.advance(ms).unwrap();
    }
    assert_eq!(w.now_ms(), 75);
    rejected(&mut w);
    let mut trace = vec![w.digest()];
    let cut = request(&w, 7, P, b"remove 1 0 0");
    let receipt = w.submit(cut.clone()).unwrap();
    trace.push(w.digest());
    assert_eq!(w.submit(cut), Ok(receipt));
    assert_eq!(trace.last(), Some(&w.digest()));
    w.advance(125).unwrap();
    trace.push(w.digest());
    let m = &w.snapshot::<MachineSnapshot>().unwrap().1.machines[0];
    let fuel = w.snapshot::<PowerReading>().unwrap().1.energy[&BlockPos::new(0, 0, 0)];
    // 75 ms 时拆线，只有最初 75 ms × 每毫秒 20 毫单位的供能。
    assert_eq!(
        (m.progress_ms, m.energy_used, fuel),
        (Some(75), 1500, 598_500)
    );
    trace
}

#[test]
fn joint_rejection_and_retry_are_independent_of_threads_and_segments() {
    let expected = replay(1, &[75]);
    for threads in [1, 2, 4, 8] {
        assert_eq!(replay(threads, &[50, 25]), expected);
        assert_eq!(replay(threads, &[11, 38, 1, 3, 22]), expected);
    }
}
