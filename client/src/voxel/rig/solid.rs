//! 把一个实体变成三角形。贴图是带边框的 16×16 材质块：面从两头往中间取样，
//! 所以多小的面都有完整的亮边和暗边，几十台机器可以共用同一批贴图。

use super::occlude::Around;
use super::{Drum, Form, Slots, Solid};
use crate::voxel::drops::FACES;
use crate::voxel::mesh::MeshPart;
use crate::voxel::vertex::{flags, turned_normal, ChunkVertex};
use glam::{Mat4, Vec3, Vec3Swizzles};

const SIDES: [&str; 6] = ["east", "west", "up", "down", "south", "north"];

/// 边上单独切出一条，缝隙的暗边才不会铺满整个面。
const HEM: f32 = 1.5;

/// 一个面：左下角、向右与向上的单位向量、宽高。
struct Panel {
    corner: Vec3,
    right: Vec3,
    up: Vec3,
    normal: Vec3,
    size: [f32; 2],
}

/// 一批实体共用的画法。
pub(super) struct Style<'a> {
    pub slots: &'a Slots,
    pub light: [u8; 2],
    /// 周围的实体，用来算墙角暗部和去掉被盖住的面。
    pub near: Option<&'a Around>,
    /// 远看用的粗形状：每面一张四边形，圆柱最多八棱。
    pub coarse: bool,
}

struct Paint<'a> {
    world: Mat4,
    tile: u16,
    light: [u8; 2],
    flags: u8,
    near: Option<&'a Around>,
    coarse: bool,
}

pub(super) fn push(s: &Solid, world: Mat4, style: &Style, out: &mut MeshPart) {
    let light = style.light;
    let world = s.turn.map_or(world, |t| {
        let p = Vec3::from(t.pivot);
        let turn = Mat4::from_axis_angle(t.axis.unit(), t.deg.to_radians());
        world * Mat4::from_translation(p) * turn * Mat4::from_translation(-p)
    });
    let tile = |keys: &[&str]| {
        let name = keys.iter().find_map(|k| s.tex.get(*k));
        name.and_then(|n| style.slots.get(n)).copied().unwrap_or(0)
    };
    let glow = if s.glow { flags::EMISSIVE } else { 0 };
    let mut paint = Paint {
        world,
        tile: 0,
        light: if s.glow { [255, light[1]] } else { light },
        flags: flags::FINE_UV | glow,
        near: style.near.filter(|_| s.turn.is_none() && !s.glow),
        coarse: style.coarse,
    };
    match s.form {
        Form::Box(b) => {
            let (lo, hi) = (Vec3::new(b[0], b[1], b[2]), Vec3::new(b[3], b[4], b[5]));
            for (i, (n, r, u)) in FACES.iter().enumerate() {
                let level = !(2..4).contains(&i);
                let side = if level { "side" } else { SIDES[i] };
                paint.tile = tile(&[SIDES[i], side, "all"]);
                let (n, r, u) = (Vec3::from(*n), Vec3::from(*r), Vec3::from(*u));
                let (mid, half) = ((lo + hi) / 2., (hi - lo) / 2.);
                let extent = |a: Vec3| (a.abs() * half).element_sum();
                let panel = Panel {
                    corner: mid + n * extent(n) - r * extent(r) - u * extent(u),
                    right: r,
                    up: u,
                    normal: n,
                    size: [extent(r) * 2., extent(u) * 2.],
                };
                paint.panel(&panel, out);
            }
        }
        Form::Drum(d) => {
            let (body, cap) = (tile(&["all"]), tile(&["cap", "all"]));
            paint.near = None;
            drum(&d, &mut paint, body, cap, out);
        }
    }
}

/// 边上的一截：沿边的起止，与两端的贴图坐标（1/32 格）。
#[derive(Clone, Copy)]
struct Strip {
    from: f32,
    to: f32,
    tex: [u8; 2],
}

impl Strip {
    fn new(from: f32, to: f32, tex: [u8; 2]) -> Self {
        Self { from, to, tex }
    }

    /// 在 `at` 处切成两截。
    fn split(self, at: f32) -> [Self; 2] {
        let mid = self.tex[0] + texel(at - self.from);
        [
            Self::new(self.from, at, [self.tex[0], mid]),
            Self::new(at, self.to, [mid, self.tex[1]]),
        ]
    }
}

fn texel(units: f32) -> u8 {
    (units * 2.).round().clamp(0., 32.) as u8
}

/// 把一条边切成几截：两头各取贴图的一端，中间按格重复内侧花纹。
fn strips(len: f32, hem: bool) -> Vec<Strip> {
    let mut out = Vec::new();
    if len <= 16. {
        let left = (len / 2.).ceil().min(len);
        out.push(Strip::new(0., left, [0, texel(left)]));
        if len > left {
            out.push(Strip::new(left, len, [texel(16. - (len - left)), 32]));
        }
    } else {
        out.push(Strip::new(0., 8., [0, 16]));
        let mut x = 8.;
        while x < len - 8. - 1e-3 {
            let step = (len - 8. - x).min(14.);
            out.push(Strip::new(x, x + step, [2, texel(1. + step)]));
            x += step;
        }
        out.push(Strip::new(len - 8., len, [16, 32]));
    }
    if hem && len > HEM * 3. {
        let (first, last) = (out[0], out[out.len() - 1]);
        if last.to - last.from > HEM {
            out.pop();
            out.extend(last.split(len - HEM));
        }
        if first.to - first.from > HEM {
            out.splice(0..1, first.split(HEM));
        }
    }
    out
}

impl Paint<'_> {
    fn panel(&self, p: &Panel, out: &mut MeshPart) {
        let point = |x: f32, y: f32| p.corner + p.right * x + p.up * y;
        let [w, h] = p.size;
        let shade = |at: Vec3| {
            self.near
                .map_or(0, |a| a.shade(at, p.normal, p.right, p.up))
        };
        let corners = [point(0., 0.), point(w, 0.), point(w, h), point(0., h)];
        if self.near.is_some_and(|a| a.covers(corners, p.normal)) {
            return;
        }
        let hem = self.near.is_some();
        let normal = turned_normal(self.world.transform_vector3(p.normal));
        let strips = |len| {
            if self.coarse {
                vec![Strip::new(0., len, [0, 32])]
            } else {
                strips(len, hem)
            }
        };
        for a in strips(w) {
            // 贴图从上往下数，面从下往上走。
            for b in strips(h) {
                let ([u0, u1], [v0, v1]) = (a.tex, b.tex.map(|v| 32 - v));
                let quad = [
                    (a.from, b.from, u0, v0),
                    (a.to, b.from, u1, v0),
                    (a.to, b.to, u1, v1),
                    (a.from, b.to, u0, v1),
                ];
                let quad = quad.map(|(x, y, u, v)| {
                    let at = point(x, y);
                    self.vertex(at, normal, u, v, shade(at))
                });
                push_quad(quad, out);
            }
        }
    }

    fn vertex(&self, at: Vec3, normal: u8, u: u8, v: u8, ao: u8) -> ChunkVertex {
        ChunkVertex {
            pos: self.world.transform_point3(at).to_array(),
            normal,
            u,
            v,
            tile: self.tile,
            block_light: self.light[0],
            sky_light: self.light[1],
            ao,
            flags: self.flags,
        }
    }
}

fn push_quad(v: [ChunkVertex; 4], out: &mut MeshPart) {
    let base = out.vertices.len() as u32;
    // 沿较亮的对角线切，墙角的暗部才对称。
    let order = if v[0].ao + v[2].ao > v[1].ao + v[3].ao {
        [1, 2, 3, 1, 3, 0]
    } else {
        [0, 1, 2, 0, 2, 3]
    };
    out.vertices.extend(v);
    out.indices.extend(order.map(|i| base + i));
}

fn drum(d: &Drum, paint: &mut Paint, body: u16, cap: u16, out: &mut MeshPart) {
    let axis = d.axis.unit();
    // 任取两条与轴垂直、成右手系的方向。
    let (a, b) = (axis.zxy(), axis.yzx());
    let centre = Vec3::from(d.at) * (Vec3::ONE - axis);
    let n = d.sides.clamp(3, if paint.coarse { 8 } else { 32 });
    let angle = |i: f32| (i + 0.5) / n as f32 * std::f32::consts::TAU;
    let rim = |i: f32, r: f32| centre + (a * angle(i).cos() + b * angle(i).sin()) * r;
    for i in 0..n {
        let i = i as f32;
        let (p, q) = (rim(i, d.radius), rim(i + 1., d.radius));
        paint.tile = body;
        paint.panel(&wall(p, q, axis, d.span), out);
        if d.hollow > 0. {
            let (p, q) = (rim(i, d.hollow), rim(i + 1., d.hollow));
            paint.panel(&wall(q, p, axis, d.span), out);
        }
        paint.tile = cap;
        let inner = d.hollow.max(0.);
        // 外圈一条取贴图亮边，里面按位置取花纹。
        let lip = (d.radius - 1.).max(inner);
        for (end, at) in [(1., d.span[1]), (-1., d.span[0])] {
            let normal = turned_normal(paint.world.transform_vector3(axis * end));
            let lift = axis * at;
            let mut ring = |r0: f32, r1: f32, edge: bool| {
                let spots = [(i, r1), (i + 1., r1), (i + 1., r0), (i, r0)];
                let mut quad = spots.map(|(k, r)| {
                    let flat = rim(k, r) - centre;
                    let (u, v) = if edge {
                        (8. + (k - i) * 2., if r == r1 { 0. } else { 1. })
                    } else {
                        (8. + flat.dot(a), 8. + flat.dot(b))
                    };
                    paint.vertex(centre + flat + lift, normal, texel(u), texel(v), 0)
                });
                if end < 0. {
                    quad.reverse();
                }
                push_quad(quad, out);
            };
            if paint.coarse {
                ring(inner, d.radius, false);
                continue;
            }
            ring(lip, d.radius, true);
            if lip > inner {
                ring(inner, lip, false);
            }
        }
    }
}

/// 棱柱的一片侧壁，从 `p` 到 `q`，外侧在 (q-p)×axis 那边。
fn wall(p: Vec3, q: Vec3, axis: Vec3, span: [f32; 2]) -> Panel {
    let along = (q - p).normalize_or_zero();
    Panel {
        corner: p + axis * span[0],
        right: along,
        up: axis,
        normal: along.cross(axis),
        size: [(q - p).length(), span[1] - span[0]],
    }
}
