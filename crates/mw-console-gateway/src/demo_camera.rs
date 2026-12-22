//! A synthetic camera for trying the camera page without a game running.

use crate::camera::{CameraHub, CameraInfo, CameraProvider};
use mw_camera::{status, Actor, ActorKind, Cargo, Facing, Machine, Scene, Volume};
use std::sync::Arc;
use std::time::{Duration, Instant};

const POS: [i32; 3] = [0, 66, 0];
const NAMES: [&str; 5] = [
    "base:air",
    "base:stone",
    "base:grass",
    "base:assembler_t2",
    "base:planks",
];

/// One camera over a floor with a few machines; every account may watch it.
pub struct DemoCamera;

impl CameraProvider for DemoCamera {
    fn cameras(&self, _account: u64) -> Vec<CameraInfo> {
        vec![CameraInfo {
            id: "demo".into(),
            name: "演示车间".into(),
            pos: POS,
            powered: true,
        }]
    }
    fn block_names(&self) -> Vec<String> {
        NAMES.map(String::from).to_vec()
    }
}

impl DemoCamera {
    /// Feeds the demo scene into `hub` on a background thread until the
    /// process ends.
    pub fn run(hub: Arc<CameraHub>) {
        std::thread::spawn(move || {
            let start = Instant::now();
            loop {
                let ms = start.elapsed().as_millis() as u64;
                if hub.due("demo", ms) {
                    let volume = Volume::new(POS, Facing::East, 16);
                    hub.update("demo", ms, volume, block, |_| true, scene(ms));
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        });
    }
}

fn block([x, y, z]: [i32; 3]) -> u16 {
    match y {
        ..=61 => 1,
        62 => 2,
        63 if z == 0 && (4..=12).contains(&x) && x % 4 == 0 => 3,
        63..=65 if x == 15 => 4,
        _ => 0,
    }
}

fn scene(ms: u64) -> Scene {
    let step = (ms / 500) as i32;
    let machine = |x, state: u8, shortfall| Machine {
        pos: [x, 63, 0],
        status: state,
        progress: if state == status::RUNNING {
            (ms % 4000 / 4) as u16
        } else {
            0
        },
        shortfall,
    };
    Scene {
        machines: vec![
            machine(4, status::RUNNING, 0),
            machine(8, status::MISSING, 3),
            machine(12, status::NO_POWER, 0),
        ],
        cargo: vec![Cargo {
            pos: [4 + step % 9, 63, 2],
            item: 1,
            count: 1,
        }],
        actors: vec![Actor {
            pos: [(6 + step % 6) * 32, 63 * 32, -4 * 32],
            kind: ActorKind::Player,
        }],
    }
}
