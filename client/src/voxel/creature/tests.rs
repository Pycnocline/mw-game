use super::*;

fn span(species: Species, down: bool) -> [Vec3; 2] {
    let skin = CreatureSkin {
        species,
        tiles: [1, 2, 3, 4, 5, 6],
        down,
    };
    let mut part = MeshPart::default();
    push_creature(
        &mut part,
        [0.; 3],
        0.,
        &ActorAnim::default(),
        &skin,
        [0, 255],
    );
    let points = part.vertices.iter().map(|v| Vec3::from(v.pos));
    points.fold([Vec3::MAX, Vec3::MIN], |[a, b], p| [a.min(p), b.max(p)])
}

#[test]
fn every_species_stands_on_the_ground() {
    for species in Species::ALL {
        let [lo, hi] = span(species, false);
        assert!(lo.y.abs() < 0.03, "{species:?} 脚底 {}", lo.y);
        assert!(hi.y > 0.5 && hi.y < 1.8, "{species:?} 高 {}", hi.y);
    }
}

#[test]
fn a_downed_hound_is_visibly_lower() {
    assert!(span(Species::Hound, true)[1].y < span(Species::Hound, false)[1].y - 0.2);
}

#[test]
fn head_is_on_the_side_the_actor_faces() {
    // yaw 为 0 面向 +Z，长吻伸在前面。
    let [lo, hi] = span(Species::Hound, false);
    assert!(hi.z > -lo.z, "前 {} 后 {}", hi.z, -lo.z);
}
