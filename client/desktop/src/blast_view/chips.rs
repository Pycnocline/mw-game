//! 被掀飞的方块碎块：带真实贴图，落地弹两下，停一会儿缩没。

use glam::{IVec3, Quat, Vec3};
use mw_blastfx::{Blast, Dice};
use mw_play::VoxelGame;
use mw_scene::voxel::vertex::{turned_normal, ChunkVertex};
use mw_scene::voxel::{ChunkMesh, CHUNK};
use mw_world::{BlockPos, BlockRegistry};
use std::collections::BTreeMap;

/// 最多同时飞着多少块。
const MOST: usize = 900;
/// 一次爆炸最多掀起多少块。
const EACH: usize = 60;

struct Chip {
    /// 从 `Chips::base` 量起。
    at: Vec3,
    vel: Vec3,
    turn: Quat,
    spin: Vec3,
    half: f32,
    tiles: [u16; 6],
    age: f32,
    life: f32,
}

pub struct Chips {
    /// 所有碎块的参照点，离世界原点再远也飞得顺。
    base: IVec3,
    all: Vec<Chip>,
    dice: Dice,
    tiles: Option<BTreeMap<String, [u16; 6]>>,
    revision: u64,
}

impl Default for Chips {
    fn default() -> Self {
        Self {
            base: IVec3::ZERO,
            all: Vec::new(),
            dice: Dice::new(11),
            tiles: None,
            revision: 0,
        }
    }
}

/// 每面的外法线、向右、向上。
const FACES: [[Vec3; 3]; 6] = [
    [Vec3::X, Vec3::NEG_Z, Vec3::Y],
    [Vec3::NEG_X, Vec3::Z, Vec3::Y],
    [Vec3::Y, Vec3::X, Vec3::NEG_Z],
    [Vec3::NEG_Y, Vec3::X, Vec3::Z],
    [Vec3::Z, Vec3::X, Vec3::Y],
    [Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y],
];
const CORNERS: [(f32, f32, [u8; 2]); 4] = [
    (-1., -1., [0, 1]),
    (1., -1., [1, 1]),
    (1., 1., [1, 0]),
    (-1., 1., [0, 0]),
];

impl Chips {
    /// 从爆炸四周的方块上掀起一批，贴图照那些方块。`cell` 是烟的格子边长，越大飞得越猛。
    pub fn fling(&mut self, game: &VoxelGame, blasts: &[Blast], cell: f32) {
        if self.all.is_empty() {
            self.base = blasts[0].at.floor().as_ivec3();
        }
        let tiles = self
            .tiles
            .get_or_insert_with(|| game.tile_blocks().into_iter().collect());
        let reg = game.registry();
        let big = cell * 4.;
        let grow = if cell < 0.5 { 1. } else { 1.9 };
        // 几处分一批；成片连锁时每一下少掀几块，留出名额给后面的。
        let each = if cell < 0.5 { EACH } else { EACH / 2 };
        let each = each.div_ceil(blasts.len());
        for b in blasts {
            let at = b.at - self.base.as_vec3();
            let reach = 3. + 3.2 * b.charges.max(1.).cbrt();
            for _ in 0..each {
                if self.all.len() >= MOST {
                    return;
                }
                let way = self.dice.way();
                // 顺着这个方向找到头一个还在的方块，碎块就从它表面飞起。
                let hit = (1..=(reach * 1.5) as i32).find_map(|k| {
                    let p = (at + way * k as f32).floor().as_ivec3() + self.base;
                    let def = reg.def(game.block(BlockPos::new(p.x, p.y, p.z))?)?;
                    let known = def.solid.then(|| tiles.get(def.name.as_str()))??;
                    Some((k as f32 - 1., *known))
                });
                let Some((far, tiles)) = hit else { continue };
                let dice = &mut self.dice;
                let out = way * Vec3::new(1., 0.3, 1.) + Vec3::Y * dice.span(0.6, 1.5);
                let go = (out + dice.way() * 0.35).normalize_or_zero();
                self.all.push(Chip {
                    at: at + way * far + Vec3::Y * 0.3,
                    vel: go * dice.span(7., 15.) * big.powf(0.42),
                    turn: Quat::from_scaled_axis(dice.way() * 3.),
                    spin: dice.way() * dice.span(3., 11.),
                    half: dice.span(0.09, 0.3) * grow,
                    tiles,
                    age: 0.,
                    life: dice.span(3.5, 6.5) * big.powf(0.3),
                });
            }
        }
    }

    pub fn step(&mut self, dt: f32, solid: &dyn Fn(IVec3) -> bool) {
        self.revision += 1;
        let base = self.base;
        let hard = |p: Vec3| solid(p.floor().as_ivec3() + base);
        // 每小步不超过六十分之一秒的四分之一，快的碎块才不会穿墙。
        let parts = (dt * 240.).ceil().clamp(1., 12.);
        for c in &mut self.all {
            c.age += dt;
            if c.vel == Vec3::ZERO {
                // 脚下被炸空了就接着掉。
                if hard(c.at - Vec3::Y * (c.half + 0.05)) {
                    continue;
                }
                c.vel.y = -0.1;
            }
            for _ in 0..parts as u32 {
                c.fly(dt / parts, &hard);
            }
        }
        self.all.retain(|c| c.age < c.life);
    }

    pub fn meshes(&self, game: &VoxelGame) -> Vec<ChunkMesh> {
        let mut all: BTreeMap<[i32; 3], ChunkMesh> = BTreeMap::new();
        let size = CHUNK;
        for c in &self.all {
            let half = c.half * ((c.life - c.age) / 0.5).clamp(0., 1.);
            let block = c.at.floor().as_ivec3() + self.base;
            let key = block.to_array().map(|v| v.div_euclid(size));
            let near = c.at - (IVec3::from(key) * size - self.base).as_vec3();
            let light = game.light_at(block).map_or((0, 15), |l| (l.block, l.sky));
            let mesh = all.entry(key).or_insert_with(|| ChunkMesh {
                key: key.map(i64::from),
                revision: self.revision,
                ..ChunkMesh::default()
            });
            c.draw(mesh, near, half, light);
        }
        all.into_values().collect()
    }

    #[cfg(test)]
    pub fn count(&self) -> usize {
        self.all.len()
    }
}

impl Chip {
    fn fly(&mut self, h: f32, hard: &dyn Fn(Vec3) -> bool) {
        self.vel.y -= 22. * h;
        self.vel *= 1. - 0.25 * h;
        let next = self.at + self.vel * h;
        let foot = next - Vec3::Y * self.half;
        if !hard(foot) {
            self.at = next;
        } else if self.vel.y < 0. && !hard(next.with_y(self.at.y)) {
            self.at.y = foot.y.floor() + 1. + self.half;
            self.vel *= Vec3::new(0.55, -0.3, 0.55);
            self.spin *= 0.5;
            if self.vel.length() < 1.2 {
                (self.vel, self.spin) = (Vec3::ZERO, Vec3::ZERO);
                // 停下来的碎块平放。
                let (yaw, _, _) = self.turn.to_euler(glam::EulerRot::YXZ);
                self.turn = Quat::from_rotation_y(yaw);
                return;
            }
        } else {
            self.vel *= Vec3::new(-0.3, 1., -0.3);
        }
        self.turn = (Quat::from_scaled_axis(self.spin * h) * self.turn).normalize();
    }

    fn draw(&self, mesh: &mut ChunkMesh, at: Vec3, half: f32, (block, sky): (u8, u8)) {
        let part = &mut mesh.opaque;
        for ([out, right, up], tile) in FACES.into_iter().zip(self.tiles) {
            let normal = turned_normal(self.turn * out);
            let first = part.vertices.len() as u32;
            for (x, y, [u, v]) in CORNERS {
                let p = at + self.turn * ((out + right * x + up * y) * half);
                part.vertices.push(ChunkVertex {
                    pos: p.to_array(),
                    normal,
                    u,
                    v,
                    tile,
                    block_light: block * 17,
                    sky_light: sky * 17,
                    ao: 0,
                    flags: 0,
                });
            }
            part.indices.extend([0, 1, 2, 0, 2, 3].map(|k| first + k));
        }
    }
}
