use super::*;
use serde_json::json;

#[test]
fn distant_scenery_never_occupies_editable_cells() {
    for cube in landscape() {
        let [x, y, z] = cube.center;
        let [w, h, d] = cube.size.map(|v| f64::from(v) * 0.5);
        assert!(
            x + w <= -10.
                || x - w >= 10.
                || y + h <= -3.
                || y - h >= 11.
                || z + d <= -8.
                || z - d >= 9.,
            "scenery intersects editable grid: {cube:?}"
        );
    }
}

#[test]
fn rebuilding_a_frame_cannot_advance_or_duplicate_work() {
    let world = World::new(true);
    let before = world.view();
    let still = structures(&world);
    let frame = moving(&world, &before, 1.);
    assert_eq!(frame, moving(&world, &before, 1.));
    assert_eq!(still, structures(&world));
    assert_eq!(before, world.view());
    for cube in still.iter().chain(&frame) {
        assert!(cube.size.iter().all(|n| *n > 0. && n.is_finite()));
        assert!(cube.center.iter().all(|n| n.is_finite()));
    }
}

#[test]
fn disconnecting_the_input_only_dims_that_route() {
    let mut world = World::new(true);
    let lit = |world: &World| {
        structures(world)
            .into_iter()
            .filter(|cube| cube.color == MINT)
            .map(|cube| cube.center[0].floor() as i32)
            .collect::<BTreeSet<_>>()
    };
    assert_eq!(lit(&world), [-1, 0, 2, 3].into());
    world.edit(true, Block::Pipe).unwrap();
    assert_eq!(lit(&world), [2, 3].into());
    world.undo().unwrap();
    assert_eq!(lit(&world), [-1, 0, 2, 3].into());
}

#[test]
fn work_follows_simulated_progress_on_flat_and_vertical_tracks() {
    let path = [[0, 0, 0], [1, 0, 0], [1, 1, 0]];
    let view = json!({"transit_progress_ms":[3750,11250]});
    let mut cubes = vec![];
    motion::parcels(&mut Model::absolute(&mut cubes), &path, &view);
    let items: Vec<_> = cubes
        .iter()
        .filter(|cube| cube.glow > 0.)
        .map(|cube| cube.center)
        .collect();
    assert_eq!(items.len(), 2);
    assert_eq!([items[0][0], items[0][2]], [1., 0.5]);
    assert_eq!([items[1][0], items[1][1]], [1.5, 1.]);
    cubes.clear();
    motion::parcels(&mut Model::absolute(&mut cubes), &[], &view);
    assert!(cubes.is_empty());
}
