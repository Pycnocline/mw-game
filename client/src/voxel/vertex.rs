//! Packed chunk vertex. The byte layout is part of the renderer contract and
//! is little-endian regardless of platform.

/// Face directions in the order used by [`ChunkVertex::normal`].
pub const NORMALS: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// 斜着的面用的法线编号从这里起：[`TURNED_STEPS`] 个方位 × [`TURNED_RINGS`] 圈仰角。
/// 着色器 `surface.wgsl` 的 `normal_of` 按同一排布还原。
pub const TURNED_FIRST: u8 = 8;
pub const TURNED_STEPS: u8 = 30;
pub const TURNED_RINGS: u8 = 8;

/// 任意方向的法线编号：贴着坐标轴的用 [`NORMALS`] 的编号，其余取最近的一格方向。
pub fn turned_normal(n: glam::Vec3) -> u8 {
    let n = n.normalize_or_zero();
    for (i, axis) in NORMALS.iter().enumerate() {
        if n.dot(glam::IVec3::from(*axis).as_vec3()) > 0.9995 {
            return i as u8;
        }
    }
    let turn = n.z.atan2(n.x).rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU;
    let step = (turn * f32::from(TURNED_STEPS)).round() as u8 % TURNED_STEPS;
    let ring = ((n.y.asin() / std::f32::consts::PI + 0.5) * f32::from(TURNED_RINGS)) as u8;
    TURNED_FIRST + ring.min(TURNED_RINGS - 1) * TURNED_STEPS + step
}

/// [`turned_normal`] 编号代表的方向。编号须在斜面那一段内。
pub fn turned_direction(code: u8) -> glam::Vec3 {
    let k = code - TURNED_FIRST;
    let turn = f32::from(k % TURNED_STEPS) / f32::from(TURNED_STEPS) * std::f32::consts::TAU;
    let ring = (f32::from(k / TURNED_STEPS) + 0.5) / f32::from(TURNED_RINGS);
    let rise = (ring - 0.5) * std::f32::consts::PI;
    let (sin, cos) = turn.sin_cos();
    glam::vec3(cos * rise.cos(), rise.sin(), sin * rise.cos())
}

/// 弯在大环上的面用的六个法线编号从这里起，先后同 [`NORMALS`]：沿环、离开地面、绕截面，
/// 各有正反。方向随位置变，由着色器按顶点在环上的位置算。
pub const RING_FIRST: u8 = 248;

pub mod flags {
    /// Vertex sways with wind (foliage).
    pub const SWAY: u8 = 1;
    /// Top surface of a liquid: waves and reflections apply.
    pub const LIQUID: u8 = 2;
    /// Ignores sun and shadow (light-emitting block).
    pub const EMISSIVE: u8 = 4;
    /// `u`/`v` are 1/32 block steps inside the cell (sub-block model boxes),
    /// not whole blocks; shaders divide by [`FINE_UV_STEPS`].
    pub const FINE_UV: u8 = 8;
    /// A leaf card that does not lie on a block face; it sways. Flags have six
    /// bits, so 16 doubles as a water tone bit: water never sways, and only
    /// both bits together mean a card. Test with [`is_card`].
    pub const CARD: u8 = 16 | SWAY;

    /// A flame card: the shader shapes and colours it over time. 32 doubles as a
    /// water tone bit, so it only means flame together with [`EMISSIVE`] and
    /// without [`LIQUID`]. Test with [`is_flame`].
    pub const FLAME: u8 = 32 | EMISSIVE;

    /// A face between two leaf blocks: 32 without [`EMISSIVE`] and [`LIQUID`].
    /// A renderer may skip it, so a tree crown is a shell one can see through.
    pub const INNER_LEAF: u8 = 32;

    /// Hurt tint on an actor vertex: 16 doubles as a water tone bit, and water
    /// always sets [`LIQUID`] while cards always set [`SWAY`], so bit 16 without
    /// either marks a hurt-tinted actor vertex. The quantized intensity (1..=4,
    /// i.e. `0.25..=1.0`) lives in `ao` (`0..=3`) while lighting treats AO as `1.0`.
    /// Test with [`is_hurt`].
    pub const HURT: u8 = 16;

    /// Whether `flags` mark a flame card.
    pub fn is_flame(flags: u8) -> bool {
        flags & (FLAME | LIQUID) == FLAME
    }

    /// Whether `flags` mark a leaf card.
    pub fn is_card(flags: u8) -> bool {
        flags & CARD == CARD
    }

    /// Whether `flags` mark a hurt-tinted actor vertex.
    pub fn is_hurt(flags: u8) -> bool {
        flags & (HURT | SWAY | LIQUID) == HURT
    }

    /// Encodes a hurt tint intensity (`0.0..=1.0`) into `(ao, flags)` when
    /// `flags` has neither [`SWAY`] nor [`LIQUID`].
    pub fn apply_hurt(ao: &mut u8, flags: &mut u8, hurt: f32) {
        if hurt <= 0.0 || *flags & (SWAY | LIQUID) != 0 {
            return;
        }
        let step = (hurt.clamp(0.0, 1.0) * 4.0).round() as u8;
        if step == 0 {
            return;
        }
        *flags |= HURT;
        *ao = (step - 1).min(3);
    }
}

/// The fastest flow a water vertex can carry, in blocks per second. The top
/// water shader has the same number.
pub const FASTEST_FLOW: f32 = 1.6;

/// Steps per block of `u`/`v` when [`flags::FINE_UV`] is set.
pub const FINE_UV_STEPS: f32 = 32.;

/// Size in bytes of one packed vertex.
pub const VERTEX_BYTES: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChunkVertex {
    /// Position relative to the chunk origin, in blocks.
    pub pos: [f32; 3],
    /// Index into [`NORMALS`].
    pub normal: u8,
    /// Texture coordinate in blocks, origin at the upper left of the face as
    /// seen from outside. A quad covering several blocks counts up, and the
    /// backend samples with repeat addressing so every block shows one tile.
    /// On a water surface the two are signed and say how fast it flows along
    /// +X and +Z, 127 being [`FASTEST_FLOW`]; its texture follows the position.
    pub u: u8,
    pub v: u8,
    /// Resident texture slot; the renderer maps it to an array layer on upload.
    pub tile: u16,
    /// Smoothed block light, 0..=255.
    pub block_light: u8,
    /// Smoothed sky light, 0..=255.
    pub sky_light: u8,
    /// Ambient occlusion, 0 (fully open) ..= 3 (deep crevice).
    pub ao: u8,
    /// Bit set from [`flags`].
    pub flags: u8,
}

impl ChunkVertex {
    pub fn uv(&self) -> [f32; 2] {
        [self.u as f32, self.v as f32]
    }

    pub fn to_bytes(&self) -> [u8; VERTEX_BYTES] {
        let mut out = [0u8; VERTEX_BYTES];
        for (i, v) in self.pos.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        out[12] = self.normal;
        out[13] = self.u;
        out[14] = self.v;
        out[15] = (self.ao & 3) | (self.flags << 2);
        out[16..18].copy_from_slice(&self.tile.to_le_bytes());
        out[18] = self.block_light;
        out[19] = self.sky_light;
        out
    }

    pub fn from_bytes(b: &[u8; VERTEX_BYTES]) -> Self {
        let f = |i: usize| f32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
        Self {
            pos: [f(0), f(4), f(8)],
            normal: b[12],
            u: b[13],
            v: b[14],
            tile: u16::from_le_bytes([b[16], b[17]]),
            block_light: b[18],
            sky_light: b[19],
            ao: b[15] & 3,
            flags: b[15] >> 2,
        }
    }
}

/// Packs vertices into the upload byte layout.
pub fn pack(vertices: &[ChunkVertex]) -> Vec<u8> {
    vertices.iter().flat_map(|v| v.to_bytes()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_round_trip() {
        let v = ChunkVertex {
            pos: [1.5, -2.0, 15.0],
            normal: 3,
            u: 3,
            v: 2,
            tile: 513,
            block_light: 17,
            sky_light: 255,
            ao: 2,
            flags: flags::SWAY | flags::LIQUID,
        };
        assert_eq!(ChunkVertex::from_bytes(&v.to_bytes()), v);
        assert_eq!(pack(&[v, v]).len(), 2 * VERTEX_BYTES);
        assert_eq!(v.uv(), [3., 2.]);
    }

    #[test]
    fn hurt_flag_does_not_collide_with_card_water_or_flame() {
        assert!(!flags::is_hurt(flags::CARD));
        assert!(!flags::is_hurt(flags::LIQUID | flags::HURT));
        assert!(!flags::is_hurt(flags::FLAME));
        assert!(flags::is_hurt(flags::HURT));
        assert!(flags::is_hurt(
            flags::HURT | flags::EMISSIVE | flags::FINE_UV
        ));
        assert!(!flags::is_flame(flags::HURT | flags::EMISSIVE));
        assert!(!flags::is_card(flags::HURT | flags::FINE_UV));

        let (mut ao, mut f) = (0, flags::FINE_UV);
        flags::apply_hurt(&mut ao, &mut f, 1.0);
        assert_eq!((ao, f), (3, flags::FINE_UV | flags::HURT));

        let (mut ao, mut f) = (0, 0);
        flags::apply_hurt(&mut ao, &mut f, 0.5);
        assert_eq!((ao, f), (1, flags::HURT));

        let (mut ao, mut f) = (0, 0);
        flags::apply_hurt(&mut ao, &mut f, 0.0);
        assert_eq!((ao, f), (0, 0));
    }
}
