//! 不开图形设备，核对数据划分、帧重放和网格中的场景特征。
use super::*;
use mw_scene::voxel::vertex::flags;
use std::collections::BTreeSet;

#[test]
fn split_and_scene_partition_the_seed_space() {
    let mut seeds = BTreeSet::new();
    for split in [Split::Train, Split::Validation] {
        for scene in Scene::ALL {
            for base in [0, 1, (1 << 61) - 1] {
                let seq = Sequence::new(split, scene, base);
                assert!(seeds.insert(seq.seed()));
                assert_eq!(seq.seed() >> 63, u64::from(split == Split::Validation));
                assert_eq!(seq.seed() & ((1 << 61) - 1), base);
            }
        }
    }
}

#[test]
fn camera_and_actor_are_functions_of_the_frame_number() {
    let a = Sequence::new(Split::Train, Scene::Turn, 43);
    let b = Sequence::new(Split::Validation, Scene::Turn, 43);
    let still = a.frame(0);
    let later = a.frame(1);
    assert_eq!(still.eye, a.frame(0).eye);
    assert_ne!(still.eye, b.frame(0).eye);
    assert!(still.forward.angle_between(later.forward).to_degrees() > 5.);
    assert!((later.seconds - still.seconds - 1. / 60.).abs() < 1e-6);
    let meadow = Sequence::new(Split::Train, Scene::Meadow, 43);
    assert_eq!(meadow.actor(7), meadow.actor(7));
    assert_ne!(meadow.actor(7).actor.pos, meadow.actor(8).actor.pos);
}

#[test]
fn all_scene_materials_are_available_in_the_project_pack() {
    let set = tiles().unwrap();
    assert!(set.is_valid());
}

#[test]
fn generated_chunks_contain_the_expected_geometry_and_lights() {
    for scene in Scene::ALL {
        let seq = Sequence::new(Split::Train, scene, 0);
        let land = seq.terrain().unwrap();
        let meshes = &land.meshes;
        assert!(meshes
            .iter()
            .all(|m| m.opaque.is_valid() && m.translucent.is_valid()));
        let has_lamp = meshes.iter().any(|m| !m.lamps.is_empty());
        let has_foliage = meshes
            .iter()
            .flat_map(|m| &m.opaque.vertices)
            .any(|v| v.flags & flags::SWAY != 0);
        let has_water = meshes
            .iter()
            .flat_map(|m| &m.translucent.vertices)
            .any(|v| v.flags & flags::LIQUID != 0);
        assert_eq!(has_lamp, matches!(scene, Scene::Workshop | Scene::Turn));
        assert_eq!(has_foliage, scene != Scene::Workshop);
        assert_eq!(has_water, scene == Scene::Rain);
        if scene == Scene::Rain {
            assert_eq!(
                land.rain.height(0, 0),
                (GROUND - 1) as f32 + mw_world::SOURCE_HEIGHT
            );
        }
    }
}

#[test]
fn route_switches_leave_the_default_and_animation_clock_alone() {
    let make = |seed, route| Sequence::for_route(Split::Validation, Scene::Turn, seed, route);
    for (seed, speed) in [(2400, 0.), (2401, 0.2), (2402, 1.), (2403, 0.65)] {
        let original = Sequence::new(Split::Validation, Scene::Turn, seed);
        let motion = make(seed, Route::Motion);
        assert_eq!(original.path(), "walk");
        assert_ne!(original.frame(0).eye, original.frame(1).eye);
        assert_eq!(motion.speed(), speed);
        assert_eq!(original.frame(31).seconds, motion.frame(31).seconds);
        assert_eq!(motion.path() == "still", seed == 2400);
        assert_eq!(motion.frame(0).eye == motion.frame(31).eye, seed == 2400);
    }
    let stress = make(2562, Route::Stress);
    assert_eq!(stress.frame(0).eye.x, f64::from(1.6_f32));
    assert_eq!(stress.frame(31).eye.z, 8.);
    assert!(stress.frame(31).eye.x < -1.5);
}

#[test]
fn paired_layouts_keep_seed_partition_and_have_distinct_views_and_meshes() {
    for scene in Scene::ALL {
        let old = Sequence::for_route(Split::Train, scene, 22, Route::Motion);
        let mut extra = Sequence::for_route(Split::Train, scene, 22, Route::Motion);
        extra.extra = true;
        assert_eq!(old.seed(), extra.seed());
        assert_eq!(old.path(), extra.path());
        assert_ne!(old.hour(), extra.hour());
        assert_ne!(old.frame(0).eye, extra.frame(0).eye);
        assert_ne!(old.frame(0).forward, extra.frame(0).forward);
        let land = extra.terrain().unwrap();
        assert!(land
            .meshes
            .iter()
            .all(|m| m.opaque.is_valid() && m.translucent.is_valid()));
        let has_water = land
            .meshes
            .iter()
            .flat_map(|m| &m.translucent.vertices)
            .any(|v| v.flags & flags::LIQUID != 0);
        assert_eq!(has_water, matches!(scene, Scene::Rain | Scene::Turn));
        assert_eq!(
            land.meshes.iter().any(|m| !m.lamps.is_empty()),
            scene != Scene::Meadow
        );
        let mesh_counts = |terrain: &terrain::Terrain| {
            terrain
                .meshes
                .iter()
                .map(|m| (m.opaque.vertices.len(), m.translucent.vertices.len()))
                .collect::<Vec<_>>()
        };
        assert_ne!(mesh_counts(&old.terrain().unwrap()), mesh_counts(&land));
    }
}
