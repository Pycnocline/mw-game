use super::*;
use mw_mod_structure::star_forge_blueprint;
use mw_player::Player;
use mw_space_walk::Rider;
use std::collections::HashSet;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

const FORGE: BlockPos = BlockPos::new(100, 4, -40);

fn registry() -> Arc<Registry> {
    static SHARED: OnceLock<Arc<Registry>> = OnceLock::new();
    let open = || {
        let small = mw_stream::StreamConfig {
            radius_h: 1,
            radius_v: 1,
            threads: 1,
            ..Default::default()
        };
        VoxelGame::open(None, 1, small).unwrap().registry.clone()
    };
    SHARED.get_or_init(open).clone()
}

/// 用游戏里实际的姿态转，四个朝向都不能碰到熔炉静止的方块。
#[test]
fn turning_rings_never_touch_the_standing_forge() {
    let registry = registry();
    let forge = star_forge_blueprint(&*registry).unwrap();
    let rings: Vec<_> = STAR_FORGE_ROTORS
        .iter()
        .map(|r| (r, r.cells(&*registry).unwrap()))
        .collect();
    for facing in Facing::ALL {
        let still: HashSet<[i32; 3]> = forge
            .cells
            .iter()
            .map(|c| FORGE.offset(facing.rotate(c.at)))
            .map(|p| [p.x, p.y, p.z])
            .collect();
        for (rotor, cells) in &rings {
            assert!(cells.len() > 1000);
            for step in 0..12 {
                let now = (rotor.lap_seconds.abs() * 1000.0) as u64 * step / 12 + 137 * step;
                let pose = pose(rotor, FORGE, facing, now).unwrap();
                for (cell, _) in cells {
                    for k in 0..8 {
                        let corner = [k & 1, k >> 1 & 1, k >> 2];
                        let inner = [0, 1, 2]
                            .map(|i| f64::from(cell[i]) + 0.01 + 0.98 * f64::from(corner[i]));
                        let at = pose.point_out(inner).map(|v| v.floor() as i32);
                        assert!(!still.contains(&at), "{} {facing:?} {at:?}", rotor.id);
                    }
                }
            }
        }
    }
}

struct Nothing;

impl mw_player::VoxelView for Nothing {
    fn medium(&self, _: glam::IVec3) -> mw_player::Medium {
        mw_player::Medium::Air
    }
}

#[test]
fn a_person_in_the_way_is_pushed_out_and_never_carried() {
    let registry = registry();
    let mut rotors = Rotors::default();
    let mut rider = Rider::default();
    let formed = [(FORGE, Facing::North)];
    rotors.follow(&formed, 0, &registry, None);
    let near: Vec<_> = rotors.nearby().collect();
    assert_eq!(near.len(), STAR_FORGE_ROTORS.len());
    let (cell, _) = near[0].space.cells()[0];
    let inner = [cell.x, cell.y, cell.z].map(|v| f64::from(v) + 0.5);
    let at = near[0].placed.pose.point_out(inner);
    let mut player = Player::new(glam::Vec3::from(at.map(|v| v as f32)), Default::default());
    let start = player.body.pos;
    for frame in 1..120 {
        rotors.follow(&formed, frame * 16, &registry, None);
        let near: Vec<_> = rotors.nearby().collect();
        rider.update(&mut player, &near, &Nothing, &*registry, 0.016);
        assert_eq!(rider.current(), None);
    }
    assert!(player.body.pos.distance(start) > 0.3);
}

#[test]
fn rings_show_when_the_forge_forms_and_go_when_it_breaks() {
    let registry = registry();
    let slots: SlotMap = Arc::new(|t| t as u16);
    let mut rotors = Rotors::default();
    let paint = |rotors: &mut Rotors| {
        let mut out = SpaceDraws::default();
        let outlook = Outlook {
            eye: glam::Vec3::new(FORGE.x as f32, FORGE.y as f32, FORGE.z as f32),
            sight: 1e6,
        };
        rotors.paint(outlook, &mut out);
        out
    };
    rotors.follow(&[], 0, &registry, Some(&slots));
    assert!(rotors.is_empty() && rotors.parts.is_empty());

    // 两座熔炉共用网格，各自都要收到一份。
    let formed = [
        (FORGE, Facing::East),
        (FORGE.offset([400, 0, 0]), Facing::North),
    ];
    let mut got = BTreeMap::new();
    let start = Instant::now();
    while got.len() < 4 {
        assert!(start.elapsed() < Duration::from_secs(120), "网格一直没建好");
        rotors.follow(&formed, 1000, &registry, Some(&slots));
        for f in paint(&mut rotors).frames {
            if !f.meshes.is_empty() {
                assert!(got.insert(f.id.0, f.meshes.len()).is_none(), "重复上传");
            }
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    // 换维度再回来要重发。
    assert_eq!(rotors.withdraw().len(), 4);
    let back = paint(&mut rotors);
    assert!(back.frames.iter().all(|f| f.cut && !f.meshes.is_empty()));

    rotors.follow(&formed[1..], 2000, &registry, Some(&slots));
    let left = paint(&mut rotors);
    assert_eq!((left.gone.len(), left.frames.len()), (2, 2));
    rotors.follow(&[], 3000, &registry, Some(&slots));
    assert_eq!(paint(&mut rotors).gone.len(), 2);
    assert!(rotors.is_empty());
}
