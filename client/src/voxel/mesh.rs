use crate::voxel::lamps::Lamp;
use crate::voxel::vertex::ChunkVertex;
use crate::voxel::CHUNK;

/// Vertices plus a triangle-list index buffer (counter-clockwise is front).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshPart {
    pub vertices: Vec<ChunkVertex>,
    pub indices: Vec<u32>,
}

impl MeshPart {
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// True when every index points at an existing vertex and triangles are whole.
    pub fn is_valid(&self) -> bool {
        self.indices.len() % 3 == 0
            && self
                .indices
                .iter()
                .all(|&i| (i as usize) < self.vertices.len())
    }
}

/// Geometry of one chunk. Opaque and translucent triangles are kept apart so
/// the backend can draw translucent ones last, sorted by chunk distance.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChunkMesh {
    /// Chunk coordinate (block position divided by [`CHUNK`]).
    pub key: [i64; 3],
    /// Bumped by the producer on every rebuild. The backend replaces its copy
    /// only when this differs from what it holds.
    pub revision: u64,
    pub opaque: MeshPart,
    pub translucent: MeshPart,
    /// 这个区块里的灯。
    pub lamps: Vec<Lamp>,
}

impl ChunkMesh {
    pub fn is_empty(&self) -> bool {
        self.opaque.is_empty() && self.translucent.is_empty()
    }

    pub fn origin(&self) -> [f64; 3] {
        self.key.map(|k| (k * i64::from(CHUNK)) as f64)
    }

    /// World-space bounds, a whole chunk cell. Cheap and conservative.
    pub fn bounds(&self) -> ([f64; 3], [f64; 3]) {
        let o = self.origin();
        (o, o.map(|v| v + f64::from(CHUNK)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_cover_chunk() {
        let m = ChunkMesh {
            key: [-1, 0, 2],
            ..Default::default()
        };
        assert_eq!(m.bounds(), ([-16., 0., 32.], [0., 16., 48.]));
        assert!(m.is_empty());
    }

    #[test]
    fn validity_checks_indices() {
        let v = ChunkVertex {
            pos: [0.; 3],
            normal: 0,
            u: 0,
            v: 0,
            tile: 0,
            block_light: 0,
            sky_light: 0,
            ao: 0,
            flags: 0,
        };
        let ok = MeshPart {
            vertices: vec![v; 3],
            indices: vec![0, 1, 2],
        };
        assert!(ok.is_valid());
        assert!(!MeshPart {
            indices: vec![0, 1, 3],
            ..ok.clone()
        }
        .is_valid());
        assert!(!MeshPart {
            indices: vec![0, 1],
            ..ok
        }
        .is_valid());
    }
}
