//! 在弯成大环的格子里走路、飞行和瞄准。
use glam::{IVec3, Vec3};
use mw_player::{raycast, Bend, Body, Medium, MoveInput, PlayerConfig, VoxelView};
use mw_ring::RingShape;
use mw_space::Grid;
use std::collections::HashSet;

const DT: f32 = 1.0 / 120.0;

/// 地面以下全实心的大环，另可加方块。
struct Ring {
    grid: Grid,
    blocks: HashSet<IVec3>,
}

impl Ring {
    fn new() -> Self {
        Self {
            grid: Grid::Ring(RingShape::standard()),
            blocks: HashSet::new(),
        }
    }

    fn real(&self, p: Vec3) -> Vec3 {
        Vec3::from(self.grid.bend(p.as_dvec3().to_array()).map(|v| v as f32))
    }
}

impl Bend for Ring {
    fn pace(&self, at: Vec3) -> Vec3 {
        Vec3::from(
            self.grid
                .pace(at.as_dvec3().to_array(), [1.0; 3])
                .map(|v| v as f32),
        )
    }

    fn sight(&self, from: Vec3, dir: Vec3, distance: f32) -> Vec3 {
        let (from, dir) = (from.as_dvec3().to_array(), dir.as_dvec3().to_array());
        Vec3::from(
            self.grid
                .sight(from, dir, f64::from(distance))
                .map(|v| v as f32),
        )
    }
}

impl VoxelView for Ring {
    fn medium(&self, c: IVec3) -> Medium {
        let home = IVec3::new(c.x.rem_euclid(480), c.y, c.z.rem_euclid(80));
        if c.y < 0 || self.blocks.contains(&home) {
            Medium::Solid
        } else {
            Medium::Air
        }
    }

    fn bend(&self) -> Option<&dyn Bend> {
        Some(self)
    }
}

/// 朝 `yaw` 一直走 `seconds` 秒，返回身体和真实路程。
fn walk(ring: &Ring, start: Vec3, yaw: f32, seconds: f32) -> (Body, f32) {
    let cfg = PlayerConfig::default();
    let mut body = Body::new(start, &cfg);
    let input = MoveInput {
        forward: 1.0,
        ..MoveInput::default()
    };
    let mut path = 0.0;
    for i in 0..(seconds / DT) as usize {
        let before = ring.real(body.pos);
        body.step(ring, &cfg, yaw, &input, DT);
        path += before.distance(ring.real(body.pos));
        assert!(i < 10 || body.on_ground, "第 {i} 步离地，{:?}", body.pos);
    }
    (body, path)
}

/// 三处地面：内甲板、外甲板、圆弧边缘。真实速度都等于走路速度，与格子拉伸无关。
#[test]
fn walking_speed_is_the_same_everywhere() {
    let ring = Ring::new();
    let speed = PlayerConfig::default().walk_speed;
    for s in [10.0, 50.0, 30.0] {
        let (_, path) = walk(
            &ring,
            Vec3::new(5.0, 0.0, s),
            std::f32::consts::FRAC_PI_2,
            10.0,
        );
        assert!(
            (path / 10.0 - speed).abs() < speed * 0.02,
            "s = {s}，{}",
            path / 10.0
        );
    }
}

#[test]
fn a_full_lap_comes_back_to_the_same_spot() {
    let ring = Ring::new();
    let speed = PlayerConfig::default().walk_speed;
    let start = Vec3::new(5.0, 0.0, 10.0);
    // 内甲板地面半径是中线半径减去圆角。
    let lap = std::f32::consts::TAU * (480.0 / std::f32::consts::TAU - 6.0);
    let (body, _) = walk(&ring, start, std::f32::consts::FRAC_PI_2, lap / speed);
    assert!((body.pos.x - start.x - 480.0).abs() < 1.0, "{:?}", body.pos);
    assert!((body.pos.z - start.z).abs() < 0.05);
    // 跨过边缘绕截面一圈，回到内甲板。
    let around = 2.0 * 21.150_4 + std::f32::consts::TAU * 6.0;
    let (body, _) = walk(&ring, start, std::f32::consts::PI, around / speed);
    assert!((body.pos.z - start.z - 80.0).abs() < 1.0, "{:?}", body.pos);
    assert!((body.pos.x - start.x).abs() < 0.05);
}

/// 与独立做法对照：真实直线上每隔很小一段换回格子，看先进了哪一格。
#[test]
fn the_crosshair_follows_a_real_straight_line() {
    let mut ring = Ring::new();
    for i in 0..480 {
        ring.blocks.insert(IVec3::new(i, i % 3, (i * 7) % 80));
    }
    let mut hits = 0;
    for i in 0..600 {
        let a = i as f32;
        let from = Vec3::new(a * 0.8, 3.62, (a * 0.37) % 80.0);
        let (yaw, pitch) = (a * 0.7, (a * 0.31).sin() * 1.2);
        let dir = Vec3::new(
            yaw.sin() * pitch.cos(),
            pitch.sin(),
            -yaw.cos() * pitch.cos(),
        );
        let found = (0..24_000).map(|n| n as f32 * 0.0005).find_map(|t| {
            let cell = ring.sight(from, dir, t).floor().as_ivec3();
            (ring.medium(cell) == Medium::Solid).then_some((cell, t))
        });
        match (raycast(&ring, from, dir, 12.0), found) {
            (Some(hit), Some((cell, t))) => {
                hits += 1;
                assert!(
                    (hit.distance - t).abs() < 0.03,
                    "{i}: {} 与 {t}",
                    hit.distance
                );
                // 擦着棱过时两种做法可能差一格，只在明显不同时算错。
                assert!(
                    (hit.cell - cell).abs().max_element() <= 1,
                    "{i}: {hit:?} 与 {cell}"
                );
                if t > 0.0 {
                    assert_eq!(hit.normal.abs().element_sum(), 1, "{i}: {hit:?}");
                    assert_eq!(ring.medium(hit.adjacent()), Medium::Air, "{i}: {hit:?}");
                }
            }
            (None, None) => {}
            (a, b) => assert!(b.map_or(12.0, |b| b.1) > 11.9, "{i}: {a:?} 与 {b:?}"),
        }
    }
    assert!(hits > 200, "只有 {hits} 次命中，样本没有代表性");
}

/// 站在内甲板上平视前方，地面会翘起来挡住视线；直格子里永远看不到。
#[test]
fn level_sight_meets_the_rising_ground() {
    let ring = Ring::new();
    let eye = Vec3::new(478.0, 1.62, 10.0);
    let hit = raycast(&ring, eye, Vec3::X, 40.0).expect("应看到前方翘起的地面");
    // 弦长：半径 70.394，眼高 1.62。
    let floor = 480.0 / std::f32::consts::TAU - 6.0;
    let expected = (floor * floor - (floor - 1.62) * (floor - 1.62)).sqrt();
    assert!((hit.distance - expected).abs() < 0.05, "{}", hit.distance);
    assert_eq!(hit.normal, IVec3::Y);
    assert!(hit.cell.x > 480, "跨过接缝后坐标接着数");
}
