//! 示例共用的小地形：草坡、细草、石柱、水面和玻璃，只经过区块渲染器。
use mw_graphics::voxel::{pack_load, textures::TileSet};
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
/// 细草的贴图层，不属于任何方块。
const BLADES: u16 = 6;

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
        key: key.map(i64::from),
        revision: 1,
        ..Default::default()
    };
    let base = key.map(|k| k * 16);
    let opaque = |p: [i32; 3]| matches!(block(p[0], p[1], p[2]), B::Solid(_));
    for l in 0..4096 {
        let (lx, ly, lz) = (l % 16, l / 256, l / 16 % 16);
        let p = [base[0] + lx, base[1] + ly, base[2] + lz];
        let b = block(p[0], p[1], p[2]);
        if b == B::Air && grassy(p) {
            blades(&mut m.opaque, [lx, ly, lz]);
        }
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

/// 草坡上成片长草，留出一些空地。
fn grassy([x, y, z]: [i32; 3]) -> bool {
    let bare = (x * 7 + z * 13).rem_euclid(5) == 0;
    y > SEA && y == height(x, z) && block(x, y - 1, z) == B::Solid(GRASS) && !bare
}

/// 两片交叉的草叶，正反面都画。
fn blades(part: &mut MeshPart, local: [i32; 3]) {
    let [x, y, z] = local.map(|v| v as f32);
    for ends in [[[0., 0.], [1., 1.]], [[0., 1.], [1., 0.]]] {
        let base = part.vertices.len() as u32;
        for (v, up) in [(1, 0.), (0, 1.)] {
            for (u, [dx, dz]) in ends.iter().enumerate() {
                part.vertices.push(ChunkVertex {
                    pos: [x + dx, y + up, z + dz],
                    normal: 2,
                    u: u as u8,
                    v,
                    tile: BLADES,
                    block_light: 0,
                    sky_light: 255,
                    ao: 0,
                    flags: flags::SWAY,
                });
            }
        }
        let front = [0, 1, 3, 0, 3, 2];
        let back = [0, 3, 1, 0, 2, 3];
        part.indices
            .extend(front.iter().chain(&back).map(|i| base + i));
    }
}

/// 草叶贴图：七根一像素宽、高矮不一的叶子，其余透明。
fn blade_pixels(size: u32) -> Vec<u8> {
    let step = (size / 16).max(1);
    (0..size * size)
        .flat_map(|i| {
            let (x, y) = (i % size / step, i / size / step);
            let tall = 5 + (x * 11) % 10;
            let lit = x % 2 == 1 && 15 - y < tall;
            let shade = 70 + (15 - y) as u8 * 7;
            [shade / 2, shade, shade / 4, if lit { 255 } else { 0 }]
        })
        .collect()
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
    let liquid = fl & flags::LIQUID != 0;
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
            // 水面的这两项是流向，这里的水都是静的。
            u: if liquid { 0 } else { cu as u8 },
            v: if liquid { 0 } else { 1 - cv as u8 },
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
pub fn tiles() -> TileSet {
    if let Some(dir) = std::env::var_os("MW_PACK") {
        let pack = pack_load::load_dir(std::path::Path::new(&dir)).expect("材质包");
        let blocks: Vec<_> = NAMES
            .iter()
            .zip(SLOTS)
            .map(|(n, s)| (n.to_string(), s))
            .collect();
        let (mut set, log) = pack_load::PackStack::new(vec![pack]).build_tiles(&blocks, (0.6, 0.5));
        log.iter().for_each(|m| eprintln!("材质包：{m}"));
        set.layers.truncate(usize::from(BLADES));
        set.layers.push(blade_pixels(set.size));
        return set;
    }
    let mut set = TileSet::placeholder(usize::from(BLADES) + 1);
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
    set.layers[usize::from(BLADES)] = blade_pixels(set.size);
    set
}

/// 整块地形的区块网格。
pub fn chunks() -> Vec<ChunkMesh> {
    (0..3)
        .flat_map(|x| (0..2).flat_map(move |y| (0..3).map(move |z| mesh([x, y, z]))))
        .collect()
}
