//! 火苗部件的网格：不画盒面，改画两片竖直面片，尖端盒子并进下面那团。

use mw_world::*;
use std::sync::Arc;

fn part(min: [u8; 3], max: [u8; 3], flame: bool, tilt: Tilt) -> PartBox {
    PartBox {
        aabb: Aabb::new(min, max),
        textures: [1; 6],
        tilt,
        glow: false,
        flame,
    }
}

fn meshed(parts: Vec<PartBox>) -> Vec<Vertex> {
    let mut r = Registry::new();
    let shape = Shape::Parts(Arc::new(PartsShape::new(parts, None).unwrap()));
    let id = r
        .register(BlockDef {
            opaque: false,
            solid: false,
            shape,
            ..BlockDef::solid("base:torch", 1)
        })
        .unwrap();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    world.set_block(BlockPos::new(4, 4, 4), id);
    let mesh = FaceCullMesher.mesh(&world, &r, ChunkPos::new(0, 0, 0));
    mesh.opaque.vertices
}

/// 一团火苗加它的尖端：只出两片竖直面片，高度盖过尖端，不画盒面。
#[test]
fn a_flame_and_its_tip_become_two_upright_cards() {
    let body = part([13, 18, 13], [19, 24, 19], true, Tilt::NONE);
    let tip = part([15, 24, 15], [17, 27, 17], true, Tilt::NONE);
    let v = meshed(vec![body, tip]);
    assert_eq!(v.len(), 8);
    assert!(v.iter().all(|v| v.flags & FLAG_FLAME == FLAG_FLAME));
    let top = v.iter().map(|v| v.pos[1]).fold(f32::MIN, f32::max);
    assert!(top > 4.0 + 27.0 / 32.0, "面片盖过尖端：{top}");
    assert!(v.iter().all(|v| (0.0..=1.0).contains(&v.uv[1])));
}

/// 斜着的火把：根跟着盒子走，火苗仍然竖直；两团火苗各有自己的序号。
#[test]
fn tilted_flames_stay_upright_and_each_has_its_own_order() {
    let tilt = Tilt {
        dir: 2,
        deg: 25,
        pivot: [16, 0, 16],
        shift: [0, 6, -11],
    };
    let leaning = part([13, 18, 13], [19, 24, 19], true, tilt);
    let other = part([2, 0, 2], [8, 8, 8], true, Tilt::NONE);
    let v = meshed(vec![leaning, other]);
    assert_eq!(v.len(), 16);
    for card in v.chunks(4) {
        assert_eq!(card[0].pos[0], card[3].pos[0], "两条竖边不倾斜");
        assert_eq!(card[0].pos[2], card[3].pos[2]);
    }
    assert_eq!(v[0].uv[0], 0.0);
    assert_eq!(v[8].uv[0], 1.0);
}
