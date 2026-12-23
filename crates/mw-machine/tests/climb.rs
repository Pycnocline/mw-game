//! 机器上的梯子和平台真的能用：放一个玩家大小的身体，照玩家的走法爬上去、走过去。

use glam::Vec3;
use mw_machine::machine_bodies::{hulls, register_hulls};
use mw_player::body::Body;
use mw_player::{MoveInput, PlayerConfig, WorldView};
use mw_world::body::{cells_of, mend, turned};
use mw_world::*;

struct Yard {
    reg: Registry,
    world: World,
    cfg: PlayerConfig,
}

impl Yard {
    /// 一片空地，主格放在原点。
    fn new() -> Self {
        let mut reg = Registry::new();
        reg.register(BlockDef::solid("base:stone", 1)).unwrap();
        register_hulls(&mut reg).unwrap();
        Self {
            reg,
            world: World::new(),
            cfg: PlayerConfig::default(),
        }
    }

    fn put(&mut self, name: &str, turn: u8) {
        self.world = World::new();
        let stone = self.reg.lookup("base:stone").unwrap();
        for x in -4..4 {
            for z in -4..4 {
                self.world
                    .insert_chunk(ChunkPos::new(x, -1, z), Chunk::filled(stone));
                for y in 0..3 {
                    self.world
                        .insert_chunk(ChunkPos::new(x, y, z), Chunk::default());
                }
            }
        }
        self.world.drain_events();
        let first = self.reg.lookup(&format!("base:{name}")).unwrap();
        let block = BlockId(first.0 + u32::from(turn));
        self.world
            .set_block_with(BlockPos::new(0, 0, 0), block, &self.reg);
        loop {
            let events = self.world.drain_events();
            if events.is_empty() {
                break;
            }
            assert!(mend(&mut self.world, &self.reg, &events).is_empty());
        }
    }

    /// 朝 `way`（弧度，0 朝北）走 `seconds` 秒。
    fn walk(&self, body: &mut Body, way: f32, input: MoveInput, seconds: f32) {
        let view = WorldView::new(&self.world, &self.reg);
        let dt = 1. / self.cfg.tick_hz;
        for _ in 0..(seconds / dt) as u32 {
            body.step(&view, &self.cfg, way, &input, dt);
        }
    }
}

const AHEAD: MoveInput = MoveInput {
    forward: 1.,
    right: 0.,
    jump: false,
    sneak: false,
    sprint: false,
};

/// 造型坐标（朝北，西下北角起，1/16 格）换成主格在原点、转到 `turn` 的位置。
fn spot(name: &str, turn: u8, [x, y, z]: [f32; 3]) -> Vec3 {
    let hull = hulls().iter().find(|h| h.block == name).unwrap();
    let home = hull.home();
    let (x, z) = (x / 16. - home[0] as f32 - 0.5, z / 16. - 0.5);
    let (x, z) = match turn {
        0 => (x, z),
        1 => (-z, x),
        2 => (-x, -z),
        _ => (z, -x),
    };
    Vec3::new(x + 0.5, y / 16., z + 0.5)
}

#[test]
fn the_polymer_reactor_is_climbed_circled_and_walked_under() {
    const NAME: &str = "refinery_polymerizer_t4";
    let mut yard = Yard::new();
    for turn in 0..4u8 {
        yard.put(NAME, turn);
        let south = std::f32::consts::PI + std::f32::consts::FRAC_PI_2 * f32::from(turn);
        // 从支腿和下料管之间走到釜底下。
        let mut under = Body::new(spot(NAME, turn, [32., 8., -8.]), &yard.cfg);
        yard.walk(&mut under, south, AHEAD, 1.5);
        let gone = (under.pos.as_vec3() - spot(NAME, turn, [32., 0., -8.])).length();
        assert!(
            gone > 5. && under.pos.as_vec3().y < 1.,
            "朝向 {turn} 停在 {}",
            under.pos.as_vec3()
        );
        let mut body = Body::new(spot(NAME, turn, [52., 8., -8.]), &yard.cfg);
        yard.walk(&mut body, south, AHEAD, 0.6);
        yard.walk(&mut body, south, AHEAD, 4.);
        let deck = 114. / 16.;
        assert!(
            (body.pos.as_vec3().y - deck).abs() < 0.02,
            "朝向 {turn} 停在 {}",
            body.pos.as_vec3()
        );
        // 贴着护栏里面绕一圈，掉不下去，也没有卡住。
        let centre = spot(NAME, turn, [52., 114., 60.]);
        let around = |p: Vec3| (p.z - centre.z).atan2(p.x - centre.x);
        let (mut last, mut gone) = (around(body.pos.as_vec3()), 0.);
        for _ in 0..240 {
            let out = Vec3::new(
                body.pos.as_vec3().x - centre.x,
                0.,
                body.pos.as_vec3().z - centre.z,
            );
            let a = around(body.pos.as_vec3());
            // 沿圆周走，离得太近就往外偏，太远往里偏。
            let lean = (out.length() - 38.6 / 16.) * 1.5;
            let dir = Vec3::new(-a.sin(), 0., a.cos()) - out.normalize() * lean;
            yard.walk(&mut body, dir.x.atan2(-dir.z), AHEAD, 0.05);
            let now = around(body.pos.as_vec3());
            let step = (now - last + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU);
            gone += step - std::f32::consts::PI;
            last = now;
            assert!(
                (body.pos.as_vec3().y - deck).abs() < 0.02,
                "走到 {} 掉下去了",
                body.pos.as_vec3()
            );
        }
        assert!(gone > std::f32::consts::TAU, "只走了 {gone} 弧度");
        // 往护栏上撞，出不去。
        let east = std::f32::consts::FRAC_PI_2;
        yard.walk(&mut body, east, AHEAD, 2.);
        assert!((body.pos.as_vec3().y - deck).abs() < 0.02, "护栏没挡住");
    }
}

#[test]
fn every_cell_of_a_machine_turns_with_it() {
    let yard = {
        let mut y = Yard::new();
        y.put("refinery_polymerizer_t4", 0);
        y
    };
    let first = yard.reg.lookup("base:refinery_polymerizer_t4").unwrap();
    let north: Vec<_> = cells_of(&yard.reg, BlockPos::new(0, 0, 0), first).collect();
    for turn in 1..4 {
        let block = BlockId(first.0 + turn);
        let hull = |id: BlockId| yard.reg.def(id).unwrap().hull.clone().unwrap();
        for at in &north {
            let off = delta3([at.x, at.y, at.z], [0; 3]);
            let (a, b) = (
                hull(first).solid(off),
                hull(block).solid(turned(off, turn as u8)),
            );
            let volume = |b: &[state::Aabb]| -> u32 {
                b.iter()
                    .map(|b| {
                        (0..3)
                            .map(|i| u32::from(b.max[i] - b.min[i]))
                            .product::<u32>()
                    })
                    .sum()
            };
            assert_eq!((a.len(), volume(&a)), (b.len(), volume(&b)), "{off:?}");
        }
    }
}

/// 一把梯子：占着的平面范围（世界坐标，格）和上下两头的高度。
struct Ladder {
    low: Vec3,
    high: Vec3,
}

/// 朝北放在原点的机器上所有的梯子，挨着的盒子算同一把。
fn ladders(yard: &Yard, name: &str) -> Vec<Ladder> {
    let first = yard.reg.lookup(&format!("base:{name}")).unwrap();
    let Some(hull) = yard.reg.def(first).unwrap().hull.clone() else {
        return Vec::new();
    };
    let mut out: Vec<Ladder> = Vec::new();
    for at in cells_of(&yard.reg, BlockPos::new(0, 0, 0), first) {
        let base = Vec3::new(at.x as f32, at.y as f32, at.z as f32);
        for b in hull.climb(delta3([at.x, at.y, at.z], [0; 3])) {
            let corner = |c: [u8; 3]| base + Vec3::from(c.map(f32::from)) / 32.;
            let mut new = Ladder {
                low: corner(b.min),
                high: corner(b.max),
            };
            let slack = Vec3::new(0.05, 0.6, 0.05);
            while let Some(n) = out.iter().position(|l| {
                (l.low - slack).cmple(new.high).all() && (l.high + slack).cmpge(new.low).all()
            }) {
                let old = out.swap_remove(n);
                new.low = new.low.min(old.low);
                new.high = new.high.max(old.high);
            }
            out.push(new);
        }
    }
    out
}

/// 每把梯子都要有一面能走到跟前，一路往前就爬到顶，站稳在顶端齐平的地方。
#[test]
fn every_ladder_leads_onto_something() {
    let mut yard = Yard::new();
    let (mut stuck, mut seen) = (Vec::new(), 0);
    for hull in hulls() {
        if ladders(&yard, hull.block).is_empty() {
            continue;
        }
        yard.put(hull.block, 0);
        for l in ladders(&yard, hull.block) {
            seen += 1;
            let mid = (l.low + l.high) / 2.;
            let best = (0..4)
                .map(|side| {
                    let way = std::f32::consts::FRAC_PI_2 * side as f32;
                    let ahead = Vec3::new(way.sin(), 0., -way.cos());
                    let from = Vec3::new(mid.x, l.low.y + 0.02, mid.z) - ahead * 0.75;
                    let mut body = Body::new(from, &yard.cfg);
                    let mut top = f32::MIN;
                    for _ in 0..((l.high.y - l.low.y) * 8. + 20.) as u32 {
                        yard.walk(&mut body, way, AHEAD, 0.1);
                        let y = body.pos.as_vec3().y;
                        if body.on_ground && y > l.high.y - 0.1 {
                            // 再往前走一步，得还在上面。
                            yard.walk(&mut body, way, AHEAD, 0.2);
                            return body.pos.as_vec3().y;
                        }
                        top = top.max(y.min(l.high.y - 0.11));
                    }
                    top
                })
                .fold(f32::MIN, f32::max);
            if best < l.high.y - 0.1 {
                stuck.push(format!(
                    "{}：梯子 {}..{}，最高到 {best}",
                    hull.block, l.low, l.high
                ));
            }
        }
    }
    assert!(stuck.is_empty(), "\n{}", stuck.join("\n"));
    assert!(seen >= 8, "只找到 {seen} 把梯子");
}
