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

    /// Whether `flags` mark a leaf card.
    pub fn is_card(flags: u8) -> bool {
        flags & CARD == CARD
    }
}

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
}
