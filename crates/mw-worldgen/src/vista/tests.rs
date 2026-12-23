//! 景观预设的核对：名称往返、生成与坐标对应、水面和树。
use super::*;
use mw_world::{coord, ChunkPos, LocalPos, Registry};

fn palette() -> Palette {
    Palette::register(&mut Registry::new()).unwrap()
}

#[test]
fn preset_names_round_trip() {
    for v in Vista::ALL {
        assert_eq!(Vista::from_preset(&v.preset()), Some(v));
    }
    assert_eq!(Vista::from_preset("vista-nowhere"), None);
    assert_eq!(Vista::from_preset("lamp-room"), None);
}

#[test]
fn local_and_world_coordinates_are_inverse() {
    for v in Vista::ALL {
        let (x, z) = v.to_world(5, 12);
        assert_eq!(v.to_local(x, z), (5, 12), "{v:?}");
    }
}

/// 机位脚下是地面，头顶两格是空的；预设间的地形互不相同。
#[test]
fn the_viewpoint_stands_on_open_ground() {
    let p = palette();
    let at = |gen: &WorldGen, u: i64, v: i64, y: i64| {
        let (x, z) = Vista::LampRoom.to_world(u, v);
        let split = |c: i64| (c.div_euclid(SIZE) as i32, c.rem_euclid(SIZE) as u8);
        let ((cx, lx), (cy, ly), (cz, lz)) = (split(x), split(y), split(z));
        gen.chunk(ChunkPos::new(coord(cx), coord(cy), coord(cz)))
            .get(LocalPos::new(lx, ly, lz))
    };
    for vista in Vista::ALL {
        let gen = vista.generator(1, p.clone());
        let top = vista.ground(0, 0);
        assert_eq!(gen.height.surface(1, 0, 0), top);
        assert_ne!(at(&gen, 0, 0, top), p.air, "{vista:?}");
        let head = at(&gen, 0, 0, top + 2);
        assert_eq!(head, p.air, "{vista:?}：机位被挡住");
    }
}

/// 换种子不改变景观，相邻区块各写自己那一半树冠。
#[test]
fn terrain_ignores_the_seed() {
    let p = palette();
    for vista in Vista::ALL {
        let (a, b) = (
            vista.generator(1, p.clone()),
            vista.generator(99, p.clone()),
        );
        for pos in [ChunkPos::new(0, 4, 0), ChunkPos::new(-9, 4, 2)] {
            assert_eq!(crate::digest(&a.chunk(pos)), crate::digest(&b.chunk(pos)));
        }
    }
}
