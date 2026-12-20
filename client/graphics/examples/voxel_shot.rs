//! Renders a small generated landscape through the chunk renderer into a PNG.
//! Usage: cargo run -p mw-graphics --example voxel_shot -- out.png [time_of_day] [base|high] [shader_dir] [--compat]
use glam::Vec3;
use mw_graphics::voxel::{
    pack::{ShaderPack, Tier},
    pack_load,
    textures::TileSet,
    VoxelRenderer,
};
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::light::{corner_ao, flip_diagonal};
use mw_scene::voxel::vertex::{flags, ChunkVertex, NORMALS};
use mw_scene::voxel::{ChunkMesh, MeshPart};

const GRASS: u16 = 0;
const STONE: u16 = 1;
const WATER: u16 = 2;
const GLASS: u16 = 3;
/// Texture slot per face for each block kind (grass has top, side, bottom).
const SLOTS: [[u16; 6]; 4] = [[0, 0, 1, 2, 0, 0], [3; 6], [4; 6], [5; 6]];
const NAMES: [&str; 4] = ["base:grass", "base:stone", "base:water", "base:rock"];
const SEA: i32 = 5;

fn height(x: i32, z: i32) -> i32 {
    let (fx, fz) = (x as f32 * 0.21, z as f32 * 0.17);
    (6.0 + 3.5 * fx.sin() * fz.cos() + 2.0 * (fx * 0.6 + fz * 0.9).sin()) as i32
}

#[derive(Clone, Copy, PartialEq)]
enum B {
    Air,
    Solid(u16),
    Water,
    Glass,
}

fn block(x: i32, y: i32, z: i32) -> B {
    if y < 0 {
        return B::Solid(STONE);
    }
    if (20..=24).contains(&x) && (20..=22).contains(&z) && (9..=11).contains(&y) && y != 11 {
        return B::Glass;
    }
    if matches!((x, z), (12, 14) | (30, 26) | (31, 26) | (30, 27) | (31, 27)) && y < 14 {
        return B::Solid(STONE);
    }
    let h = height(x, z);
    if y < h {
        B::Solid(if y == h - 1 { GRASS } else { STONE })
    } else if y <= SEA {
        B::Water
    } else {
        B::Air
    }
}

fn sky_light(x: i32, y: i32, z: i32) -> u8 {
    if (0..48).contains(&x) && (0..48).contains(&z) && (y < height(x, z).max(SEA + 1) - 1) {
        3
    } else {
        15
    }
}

fn mesh(key: [i32; 3]) -> ChunkMesh {
    let mut m = ChunkMesh {
        key,
        revision: 1,
        ..Default::default()
    };
    let base = key.map(|k| k * 16);
    let opaque = |p: [i32; 3]| matches!(block(p[0], p[1], p[2]), B::Solid(_));
    for l in 0..4096 {
        let (lx, ly, lz) = (l % 16, l / 256, l / 16 % 16);
        let p = [base[0] + lx, base[1] + ly, base[2] + lz];
        let b = block(p[0], p[1], p[2]);
        let (tile, part, fl) = match b {
            B::Air => continue,
            B::Solid(t) => (t, &mut m.opaque, 0),
            B::Water => (WATER, &mut m.translucent, flags::LIQUID),
            B::Glass => (GLASS, &mut m.translucent, 0),
        };
        for (face, n) in NORMALS.iter().enumerate() {
            let q = [p[0] + n[0], p[1] + n[1], p[2] + n[2]];
            let nb = block(q[0], q[1], q[2]);
            if matches!(nb, B::Solid(_)) || (nb == b && b != B::Air) {
                continue;
            }
            if b == B::Water && face != 2 && !matches!(nb, B::Air) {
                continue;
            }
            quad(
                part,
                [lx, ly, lz],
                p,
                face,
                tile,
                fl,
                b == B::Water || b == B::Glass,
                &opaque,
            );
        }
    }
    m
}

#[allow(clippy::too_many_arguments)]
fn quad(
    part: &mut MeshPart,
    local: [i32; 3],
    world: [i32; 3],
    face: usize,
    tile: u16,
    fl: u8,
    flat: bool,
    opaque: &dyn Fn([i32; 3]) -> bool,
) {
    let axis = face / 2;
    let (u, v) = [(2, 1), (0, 2), (0, 1)][axis];
    let sign = if face.is_multiple_of(2) { 1 } else { -1 };
    let n = NORMALS[face];
    let front = [world[0] + n[0], world[1] + n[1], world[2] + n[2]];
    let at = |du: i32, dv: i32| {
        let mut p = front;
        p[u] += du;
        p[v] += dv;
        p
    };
    let mut verts = [None; 4];
    let mut ao = [0u8; 4];
    for (i, slot) in verts.iter_mut().enumerate() {
        let (cu, cv) = ((i & 1) as i32, (i >> 1) as i32);
        let (du, dv) = (cu * 2 - 1, cv * 2 - 1);
        ao[i] = if flat {
            0
        } else {
            corner_ao(opaque(at(du, 0)), opaque(at(0, dv)), opaque(at(du, dv)))
        };
        let mut pos = local;
        pos[axis] += (sign > 0) as i32;
        pos[u] += cu;
        pos[v] += cv;
        let sky = sky_light(front[0], front[1], front[2]);
        *slot = Some(ChunkVertex {
            pos: pos.map(|c| c as f32),
            normal: face as u8,
            u: cu as u8,
            v: 1 - cv as u8,
            tile: SLOTS[tile as usize][face],
            block_light: 0,
            sky_light: (sky as u32 * 255 / 15) as u8,
            ao: ao[i],
            flags: fl,
        });
    }
    let parity = if axis == 2 { 1 } else { -1 };
    let mut order = [0usize, 1, 3, 2];
    if sign * parity < 0 {
        order.reverse();
    }
    if flip_diagonal(order.map(|i| ao[i])) {
        order.rotate_left(1);
    }
    let base = part.vertices.len() as u32;
    part.vertices.extend(order.map(|i| verts[i].unwrap()));
    part.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
}

/// Tiles from the resource pack in `MW_PACK`, or flat colours without one.
fn tiles() -> TileSet {
    if let Some(dir) = std::env::var_os("MW_PACK") {
        let pack = pack_load::load_dir(std::path::Path::new(&dir)).expect("材质包");
        let blocks: Vec<_> = NAMES
            .iter()
            .zip(SLOTS)
            .map(|(n, s)| (n.to_string(), s))
            .collect();
        let (set, log) = pack_load::PackStack::new(vec![pack]).build_tiles(&blocks, (0.6, 0.5));
        log.iter().for_each(|m| eprintln!("材质包：{m}"));
        return set;
    }
    let mut set = TileSet::placeholder(6);
    let colours = [
        [96, 160, 70, 255],
        [96, 160, 70, 255],
        [120, 90, 60, 255],
        [128, 128, 132, 255],
        [50, 100, 200, 170],
        [190, 225, 235, 90],
    ];
    for (layer, c) in set.layers.iter_mut().zip(colours) {
        for (i, px) in layer.chunks_mut(4).enumerate() {
            let n = (((i * 2654435761usize) >> 7) & 15) as i32 - 8;
            for k in 0..3 {
                px[k] = (c[k] + n).clamp(0, 255) as u8;
            }
            px[3] = c[3] as u8;
        }
    }
    set
}

fn main() -> Result<(), String> {
    let compat = std::env::args().any(|a| a == "--compat");
    let mut args = std::env::args().skip(1).filter(|a| a != "--compat");
    let out = args.next().unwrap_or("voxel.png".into());
    let time: f32 = args.next().and_then(|t| t.parse().ok()).unwrap_or(0.42);
    let tier = match args.next().as_deref() {
        Some("high") => Tier::High,
        _ => Tier::Baseline,
    };
    let dir = args.next().map(std::path::PathBuf::from);
    let mut r = Renderer::offscreen([960, 540], compat)?;
    let pack = ShaderPack::load(dir.as_deref(), tier);
    println!("着色器：{}", r.enable_voxels(&tiles(), &pack)?);
    r.time_of_day = time;
    {
        let (v, device): (&mut VoxelRenderer, _) = r.voxels().unwrap();
        let meshes: Vec<_> = (0..3)
            .flat_map(|x| (0..2).flat_map(move |y| (0..3).map(move |z| mesh([x, y, z]))))
            .collect();
        v.upload(device, &meshes);
        println!("区块 {}", v.chunk_count());
    }
    let eye = Vec3::new(4., 14., -6.);
    let frame = Frame {
        eye,
        forward: (Vec3::new(24., 7., 20.) - eye).normalize(),
        seconds: 1.0,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 0.,
        far: 0.,
    };
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |_| {});
    r.draw(&frame, &ctx, output, Some(std::path::Path::new(&out)))?;
    let report = r.gpu_report();
    let mdi = report
        .details
        .iter()
        .find(|(k, _)| k == "multi_draw_indirect")
        .unwrap();
    let stats = r.voxel_stats().unwrap();
    println!(
        "backend={} mdi={} chunks={} pages={} draws={} shadows={}",
        report.backend,
        mdi.1,
        stats.drawn_chunks,
        stats.arena_pages,
        stats.draw_calls,
        stats.shadow_redraws
    );
    println!("已写入 {out}");
    Ok(())
}
