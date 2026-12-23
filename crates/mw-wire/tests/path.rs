//! 移动路径帧：往返一致、拒收条件和最大体积。
use mw_wire::{
    open, seal, Aboard, Kind, PathStep, PlayerPath, PlayerPose, MAX_PATH_STEPS, WIRE_VERSION,
};

fn step(sequence: u64, age_ms: u32) -> PathStep {
    PathStep {
        sequence,
        age_ms,
        pose: PlayerPose {
            feet: [sequence as f32, 64., -0.5],
            ..Default::default()
        },
    }
}

fn path(steps: Vec<PathStep>) -> PlayerPath {
    PlayerPath {
        lease: 9,
        turn: 3,
        unsettled: true,
        steps,
    }
}

#[test]
fn a_path_survives_the_wire_and_keeps_its_gaps() {
    let sent = path(vec![step(5, 300), step(9, 16), step(10, 16)]);
    assert_eq!(PlayerPath::open(&sent.seal().unwrap()).unwrap(), sent);
}

#[test]
fn disordered_empty_or_oversized_paths_are_refused() {
    let long = (1..=MAX_PATH_STEPS as u64 + 1)
        .map(|n| step(n, 0))
        .collect();
    for bad in [
        vec![],
        vec![step(0, 0)],
        vec![step(2, 5), step(2, 5)],
        vec![step(1, 5), step(2, 6)],
        vec![step(1, 60_001)],
        long,
    ] {
        assert!(path(bad).seal().is_err());
    }
    let frame = path(vec![step(1, 5), step(2, 4)]).seal().unwrap();
    let body = open(&frame).unwrap().2;
    // 头四个字节是租约、校正号、挖放标记和步数，再后面是第一步的编号。
    for (at, byte) in [(0, 0), (2, 2), (3, 1), (4, 0)] {
        let mut bad = body.to_vec();
        bad[at] = byte;
        assert!(PlayerPath::open(&seal(WIRE_VERSION, Kind::PlayerPath, &bad)).is_err());
    }
}

#[test]
fn the_longest_path_fits_one_request() {
    let steps = (0..MAX_PATH_STEPS as u64)
        .map(|n| {
            let mut s = step(u64::MAX - 1000 + n, 60_000);
            s.pose.feet = [0.; 3];
            s.pose.aboard = Some(Aboard {
                space: u32::MAX,
                ..Default::default()
            });
            s
        })
        .collect();
    let frame = path(steps).seal().unwrap();
    // 请求上限 8 KiB，留给标签、票据和维度名。
    assert!(frame.len() < 7900, "{}", frame.len());
}
