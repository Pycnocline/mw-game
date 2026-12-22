//! 大量有立体造型的机器每帧花多久：查样子（取机器状态和光照）与算姿态分开计时。
//! cargo run --release --locked -p mw-play --example rig_load -- 10000
//! 姿态一项把每台都当作在转，是最坏情况；相机在基地一角朝里看，整片都在画面里。
#![deny(missing_docs, unsafe_code)]

use glam::{Mat4, Vec3};
use mw_play::{conduit_group, VoxelGame};
use mw_player::FrameInput;
use mw_scene::voxel::rig::crowd::Viewpoint;
use mw_scene::voxel::rig::Look;
use mw_scene::voxel::{models::Models, parts::PartFrame, parts_spec::Templates, Frustum};
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};
use std::time::{Duration, Instant};

const FRAMES: usize = 300;
/// 每台占的横向格数，放得下最大的整机。
const PITCH: i32 = 3;

fn models() -> Models {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/packs/default/");
    let read = |f: &str| std::fs::read_to_string(format!("{dir}{f}")).unwrap();
    let templates = Templates::parse(&read("models/templates.json")).unwrap();
    let blocks = read("blocks.json");
    let mut models = Models::from_pack(&templates, &blocks, &conduit_group).unwrap();
    let rigs = mw_scene::voxel::rig::book::topics(dir.as_ref()).unwrap();
    models.add_rigs(&blocks, &rigs).unwrap();
    models
}

fn report(what: &str, mut times: Vec<Duration>) {
    times.sort();
    let at = |q: f64| times[((times.len() - 1) as f64 * q) as usize].as_secs_f64() * 1e3;
    println!("{what}：中位 {:.3} 毫秒，99% {:.3} 毫秒", at(0.5), at(0.99));
}

fn main() {
    let want: usize = std::env::args()
        .nth(1)
        .map_or(10_000, |s| s.parse().unwrap());
    let cfg = StreamConfig {
        radius_h: 8,
        radius_v: 3,
        threads: 4,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open_with(&models(), None, 7, cfg).unwrap();
    let step = |game: &mut VoxelGame, n: usize| {
        for _ in 0..n {
            game.frame(&FrameInput::default(), 1. / 60.);
            std::thread::sleep(Duration::from_millis(1));
        }
    };
    step(&mut game, 1500);
    let kinds = ["press_t3", "press_t4", "assembler_t4", "press", "crusher"];
    let kinds = kinds.map(|k| game.registry().lookup(&format!("base:{k}")).unwrap());
    let me = game.player().body.pos.floor().as_ivec3();
    let mut placed = 0;
    'fill: for layer in 0..9 {
        for x in (-120..120).step_by(PITCH as usize) {
            for z in (-120..120).step_by(PITCH as usize) {
                if placed == want {
                    break 'fill;
                }
                let at = BlockPos::new(me.x + x, me.y + 6 + layer * 4, me.z + z);
                if game.block(at) == Some(AIR) && game.set_block(at, kinds[placed % 5]).is_some() {
                    placed += 1;
                }
            }
        }
        step(&mut game, 4);
    }
    step(&mut game, 60);

    let mut crowd = game.rig_crowd().unwrap();
    let eye = Vec3::new(me.x as f32 - 100., me.y as f32 + 40., me.z as f32 - 100.);
    let look = Mat4::look_at_rh(eye, me.as_vec3(), Vec3::Y);
    let frustum = Frustum::from_view_proj(Mat4::perspective_rh(1.2, 1.8, 0.1, 600.) * look);
    let view = Viewpoint { eye, frustum };
    let (mut looks, mut poses) = (Vec::new(), Vec::new());
    let (mut out, mut stands) = (PartFrame::default(), 0);
    for _ in 0..FRAMES {
        step(&mut game, 1);
        let t = Instant::now();
        let mut list = game.rig_stands_seen(&view);
        looks.push(t.elapsed());
        list.iter_mut().for_each(|s| s.placed.look = Look::Run);
        let t = Instant::now();
        crowd.pose(&list, &view, &mut out);
        poses.push(t.elapsed());
        stands = list.len();
    }
    println!(
        "放下 {placed} 台，画面里有 {stands} 台，部件 {} 个，分 {} 批",
        out.instances.len(),
        out.runs.len()
    );
    report("查样子", looks);
    report("算姿态", poses);
}
