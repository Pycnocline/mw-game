use mw_world::{Aabb, BlockDef, BlockId, BlockRegistry, Registry, Shape};

#[test]
fn set_shape_replaces_the_shape_of_a_registered_block_only() {
    let mut r = Registry::new();
    let id = r.register(BlockDef::solid("base:post", 1)).unwrap();
    let shape = r.intern_shape(vec![Aabb::new([4, 0, 4], [12, 16, 12])]);
    r.set_shape(id, shape.clone()).unwrap();
    assert!(matches!(r.def(id).unwrap().shape, Shape::Boxes(_)));
    assert!(r.set_shape(BlockId(99), shape).is_err());
}
