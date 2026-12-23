//! Backend-independent scenery in world units. A machine is authored on a
//! 32-unit grid, front towards +Z. Only view-dependent parts change per frame.
mod cargo;
#[cfg(feature = "workshop")]
mod coast;
pub mod crack;
#[cfg(feature = "workshop")]
mod equipment;
#[cfg(feature = "workshop")]
mod ground;
#[cfg(feature = "workshop")]
mod motion;
pub mod outline;
#[cfg(feature = "workshop")]
mod port;
#[cfg(all(test, feature = "workshop"))]
mod tests;

#[cfg(feature = "workshop")]
use crate::world::{Block, Cell, World};
use glam::{DVec3, Vec3};
#[cfg(feature = "workshop")]
use serde_json::Value;

/// Immutable scene data, independent of the scheduler and GPU.
pub struct Frame<'a> {
    pub eye: DVec3,
    pub forward: Vec3,
    /// 镜头的上方，不必与 `forward` 垂直。平时是 `Vec3::Y`，在大环上会歪甚至倒过来。
    pub up: Vec3,
    pub seconds: f32,
    pub landscape: &'a [Cube],
    pub structures: &'a [Cube],
    pub revision: u64,
    pub moving: &'a [Cube],
    /// 垂直视野（度）；0 表示沿用旧的按宽高比取的默认值。
    pub fov: f32,
    /// 远裁剪面（方块）；0 表示默认 220。视距拉远后要跟着加大，否则远景被裁掉。
    pub far: f32,
}

pub use cargo::{cargo_cubes, fluid_cubes, CargoMark, FluidMark};
#[cfg(feature = "workshop")]
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cube {
    pub center: [f64; 3],
    pub size: [f32; 3],
    pub color: u32,
    pub glow: f32,
}

#[cfg(feature = "workshop")]
const INK: u32 = 0x182e40;
#[cfg(feature = "workshop")]
const FRAME: u32 = 0x324d60;
#[cfg(feature = "workshop")]
const STEEL: u32 = 0x6c8b9d;
#[cfg(feature = "workshop")]
const SILVER: u32 = 0xbad4d9;
#[cfg(feature = "workshop")]
const WHITE: u32 = 0xfff4dc;
#[cfg(feature = "workshop")]
const RED: u32 = 0xee5728;
#[cfg(feature = "workshop")]
const GOLD: u32 = 0xffb52b;
#[cfg(feature = "workshop")]
const TEAL: u32 = 0x119995;
#[cfg(feature = "workshop")]
const MINT: u32 = 0x57ffe0;

#[cfg(feature = "workshop")]
const DIRS: [Cell; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

#[cfg(feature = "workshop")]
struct Model<'a> {
    out: &'a mut Vec<Cube>,
    origin: [f32; 3],
    scale: f32,
}

#[cfg(feature = "workshop")]
impl<'a> Model<'a> {
    fn absolute(out: &'a mut Vec<Cube>) -> Self {
        Self {
            out,
            origin: [0.; 3],
            scale: 1.,
        }
    }

    fn device(out: &'a mut Vec<Cube>, pos: Cell) -> Self {
        Self {
            out,
            origin: pos.map(|x| x as f32),
            scale: 1. / 32.,
        }
    }

    fn add(&mut self, center: [f32; 3], size: [f32; 3], color: u32) {
        self.lit(center, size, color, 0.);
    }

    fn lit(&mut self, center: [f32; 3], size: [f32; 3], color: u32, glow: f32) {
        self.out.push(Cube {
            center: std::array::from_fn(|i| f64::from(self.origin[i] + self.scale * center[i])),
            size: size.map(|x| x * self.scale),
            color,
            glow,
        });
    }
}

#[cfg(feature = "workshop")]
pub fn landscape() -> Vec<Cube> {
    let mut cubes = Vec::with_capacity(5000);
    let mut m = Model::absolute(&mut cubes);
    coast::bay(&mut m);
    port::harbor(&mut m);
    cubes
}

#[cfg(feature = "workshop")]
pub fn structures(world: &World) -> Vec<Cube> {
    let mut cubes = Vec::with_capacity(2200);
    let active: BTreeSet<_> = world
        .transfer
        .iter()
        .chain(&world.output)
        .copied()
        .collect();
    for (&cell, &block) in &world.blocks {
        match block {
            Block::Plate | Block::Grass | Block::Rock => {
                ground::tile(&mut Model::absolute(&mut cubes), world, cell, block);
            }
            Block::Pipe | Block::Cable => {
                let lit = if block == Block::Pipe {
                    active.contains(&cell)
                } else {
                    world.live.contains(&cell)
                };
                conduit(
                    &mut Model::device(&mut cubes, cell),
                    world,
                    cell,
                    block,
                    lit,
                );
            }
            _ => equipment::build(&mut Model::device(&mut cubes, cell), block),
        }
    }
    cubes
}

#[cfg(feature = "workshop")]
pub fn moving(world: &World, view: &Value, seconds: f32) -> Vec<Cube> {
    let mut parts = Vec::with_capacity(48);
    for (&cell, &block) in &world.blocks {
        if block.machine() {
            motion::animate(
                &mut Model::device(&mut parts, cell),
                block,
                view,
                world.power,
                seconds,
            );
        }
    }
    motion::parcels(&mut Model::absolute(&mut parts), &world.transfer, view);
    parts
}

#[cfg(feature = "workshop")]
fn conduit(m: &mut Model, world: &World, cell: Cell, kind: Block, lit: bool) {
    use Block::*;
    let pipe = kind == Pipe;
    let hub = if pipe { 11. } else { 8. };
    let wire = if pipe { 7. } else { 4.5 };
    let sleeve = if pipe { SILVER } else { 0xff7822 };
    let facing = if pipe { 0x117f89 } else { INK };
    let led = if pipe { MINT } else { 0xffd356 };
    let joined = DIRS.map(|offset| {
        let target = std::array::from_fn(|i| cell[i] + offset[i]);
        match world.blocks.get(&target) {
            Some(Press | Assembler) => true,
            Some(Generator | Cable) => !pipe,
            Some(Warehouse | Pipe) => pipe,
            _ => false,
        }
    });
    if !joined[3] {
        m.add([16., 1., 16.], [hub + 2., 2., hub + 2.], FRAME);
        m.add([16., 6.5, 16.], [4., 10., 4.], STEEL);
        m.add([16., 3., 16.], [5.2, 2., 5.2], SILVER);
    }
    m.add([16.; 3], [hub; 3], FRAME);
    for (i, connected) in joined.into_iter().enumerate() {
        let axis = i / 2;
        let sign = if i % 2 == 0 { 1. } else { -1. };
        let mut section = |distance, span, width, paint, glow| {
            let mut center = [16.; 3];
            center[axis] += sign * distance;
            let mut size = [width; 3];
            size[axis] = span;
            m.lit(center, size, paint, glow);
        };
        if connected {
            section(10., 12., wire, sleeve, 0.);
            section(hub * 0.5 + 1., 2.5, hub - 0.6, facing, 0.);
            section(hub * 0.5 + 2.9, 1.2, hub - 1.2, INK, 0.);
            section(15.3, 1.35, wire + 1.4, FRAME, 0.);
        } else if i != 3 {
            section(hub * 0.5 + 0.25, 0.55, wire + 1., INK, 0.);
            if lit {
                section(hub * 0.5 + 0.65, 0.35, wire - 0.8, led, 0.86);
            } else {
                section(hub * 0.5 + 0.65, 0.35, wire - 0.8, sleeve, 0.);
            }
        }
    }
}
