//! 出几张站在大环上和从外面看大环的图，检查弯曲、法线和接缝。
//! 用法：`cargo run --release -p mw-space-mesh --example ring_shot -- [输出目录] [base|low|high|top]`
use glam::{DVec3, Vec3};
use mw_graphics::voxel::pack::{ShaderPack, Tier};
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_ring::{Flat, RingShape};
use mw_scene::scene::Frame;
use mw_scene::voxel::{Placement, RingBend, SpaceId};
use mw_space_mesh::RingMesher;
use mw_space_store::{Space, Spaces, Wrap};
use mw_world::{BlockDef, BlockId, BlockPos, Registry, AIR};
use std::path::{Path, PathBuf};

const ID: SpaceId = SpaceId(0);
const CENTRE: DVec3 = DVec3::new(0., 100., 0.);
const COLOURS: [[u8; 3]; 7] = [
    [104, 140, 84],
    [112, 150, 88],
    [70, 74, 84],
    [186, 160, 126],
    [240, 214, 150],
    [150, 156, 168],
    [120, 92, 62],
];
const HULL: BlockId = BlockId(3);
const WALL: BlockId = BlockId(4);
const LAMP: BlockId = BlockId(5);
const PLATE: BlockId = BlockId(6);
const TRUNK: BlockId = BlockId(7);

fn registry() -> Registry {
    let mut r = Registry::new();
    for i in 0..COLOURS.len() as u32 {
        let def = BlockDef::solid(&format!("shot:{i}"), i);
        let emission = if i == 4 { 14 } else { 0 };
        r.register(BlockDef { emission, ..def }).expect("登记");
    }
    r
}

/// 草地，中间一条路，路边有小屋和灯，还有一个坑；接缝上也放了东西。
fn furnish(space: &mut Space) {
    for u in 0..480 {
        for s in 0..80 {
            let road = (8..13).contains(&s) || (48..53).contains(&s);
            let top = if road {
                PLATE
            } else {
                BlockId(1 + (u / 8 + s / 8) as u32 % 2)
            };
            for h in -3..0 {
                space.set(BlockPos::new(u, h, s), top);
            }
        }
    }
    for i in 0..20 {
        let u = i * 24;
        for (s, side) in [(2, 1), (14, -1), (42, 1), (54, -1)] {
            if (i + s) % 3 == 0 {
                hut(space, [u, 0, s]);
            }
            let lamp = BlockPos::new(u + 10, 0, s + side * 4);
            space.set(lamp, TRUNK);
            space.set(lamp.offset([0, 1, 0]), TRUNK);
            space.set(lamp.offset([0, 2, 0]), LAMP);
        }
    }
    for (u, s) in (0..4).flat_map(|u| (0..4).map(move |s| (u, s))) {
        for h in -3..0 {
            space.set(BlockPos::new(u + 6, h, s + 14), AIR);
        }
    }
}

fn hut(space: &mut Space, [u, h, s]: [i32; 3]) {
    for (x, y, z) in (0..5).flat_map(|x| (0..5).flat_map(move |y| (0..5).map(move |z| (x, y, z)))) {
        let inside = (1..4).contains(&x) && y < 4 && (1..4).contains(&z);
        let door = x == 4 && z == 2 && y < 2;
        if !inside && !door {
            let id = if y == 4 { TRUNK } else { WALL };
            space.set(BlockPos::new(u + x, h + y, s + z), id);
        }
    }
}

fn tiles() -> TileSet {
    let mut set = TileSet::placeholder(COLOURS.len());
    for (layer, c) in set.layers.iter_mut().zip(COLOURS) {
        let edge = (layer.len() as f32 / 4.).sqrt() as usize;
        for (i, px) in layer.chunks_mut(4).enumerate() {
            let rim = i % edge == 0 || i / edge == 0;
            for k in 0..3 {
                px[k] = if rim { c[k] - 24 } else { c[k] };
            }
            px[3] = 255;
        }
    }
    set
}

/// 机位：站在平地坐标 `at`，朝格子里的 `look` 方向看。
fn standing(shape: &RingShape, at: [f64; 3], look: [f64; 3]) -> [Vec3; 3] {
    let f = shape.frame(at[0], at[2]);
    let axes = [f.along, f.up, f.around].map(DVec3::from_array);
    let eye = CENTRE
        + DVec3::from_array(shape.to_world(Flat {
            u: at[0],
            h: at[1],
            s: at[2],
        }));
    let forward: DVec3 = (0..3).map(|i| axes[i] * look[i]).sum();
    [
        eye.as_vec3(),
        forward.normalize().as_vec3(),
        axes[1].as_vec3(),
    ]
}

fn draw(r: &mut Renderer, [eye, forward, up]: [Vec3; 3], file: Option<&Path>) {
    let frame = Frame {
        eye: eye.into(),
        forward,
        up,
        seconds: 0.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 75.,
        far: 600.,
    };
    let ctx = egui::Context::default();
    let ui = ctx.run_ui(Default::default(), |_| {});
    r.draw(&frame, &ctx, ui, file).expect("绘制");
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let dir = PathBuf::from(args.next().unwrap_or("ring-shot".into()));
    let tier = match args.next().as_deref() {
        Some("base") => Tier::Baseline,
        Some("low") => Tier::Low,
        Some("top") => Tier::Top,
        _ => Tier::High,
    };
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let (shape, registry) = (RingShape::standard(), registry());
    let mut spaces = Spaces::new();
    let key = spaces.create(Wrap::new(shape.along(), shape.around()));
    let space = spaces.get_mut(key).ok_or("空间")?;
    furnish(space);
    let start = std::time::Instant::now();
    let mut mesher = RingMesher::new(shape, &space.cells(), HULL, &registry);
    let lit = start.elapsed();
    let meshes = mesher.step(0, usize::MAX, &registry, &|t| t as u16).meshes;
    println!(
        "光照 {lit:?}，共 {:?}，{} 个区块",
        start.elapsed(),
        meshes.len()
    );

    let mut r = Renderer::offscreen([1280, 720], false)?;
    r.keep_offscreen_target();
    r.enable_voxels(&tiles(), &ShaderPack::builtin_for(tier))?;
    let (v, device) = r.voxels().ok_or("渲染器")?;
    v.fog = [500., 900.];
    let bend = RingBend {
        radius: shape.radius() as f32,
        deck_half: (shape.deck_width() / 2.) as f32,
        lofty: true,
    };
    v.bend_space(device, ID, bend);
    v.upload_space(device, ID, &meshes);
    let place = Placement {
        at: CENTRE,
        ..Placement::REST
    };
    let far = Vec3::new(120., 150., 150.);
    let shots = [
        ("inner", standing(&shape, [6., 1.7, 10.5], [1., 0.05, 0.])),
        (
            "ceiling",
            standing(&shape, [240., 1.7, 10.5], [1., 0.1, 0.2]),
        ),
        ("rim", standing(&shape, [30., 2.5, 24.], [0.5, -0.45, 1.])),
        (
            "outer",
            standing(&shape, [260., 3.0, 50.5], [1., -0.1, 0.1]),
        ),
        ("pit", standing(&shape, [4.5, 3.5, 13.], [0.6, -1., 0.5])),
        ("far", [far, (CENTRE.as_vec3() - far).normalize(), Vec3::Y]),
    ];
    for (name, view) in shots {
        for round in 0..6 {
            let (v, device) = r.voxels().ok_or("渲染器")?;
            v.place_space(device, ID, place, false);
            let file = dir.join(format!("{name}.png"));
            draw(&mut r, view, (round == 5).then_some(&file));
        }
    }
    r.wait_idle()?;
    for (path, result) in r.take_shots() {
        result.map_err(|e| format!("{}：{e}", path.display()))?;
    }
    println!("已写入 {}", dir.display());
    Ok(())
}
