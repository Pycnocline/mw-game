//! 随机装卸与改建：区块来来去去的厂房，与区块从不流出的孪生厂房逐步相同（#1888）。
mod plant_kit;

use mw_mod_plant::PlantSite;
use mw_world::coord;
use mw_world::{BlockId, BlockPos, ChunkPos, WorldEvent, AIR};
use plant_kit::*;

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005) + 1;
        (self.0 >> 33) % n
    }

    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.below(from.len() as u64) as usize]
    }
}

struct Side {
    world: Grid,
    site: PlantSite,
    io: Io,
}

impl Side {
    fn new() -> Self {
        let (world, mut site) = built();
        let mut io = Io::default();
        run(&world, &mut site, &mut io, 100_000);
        Self { world, site, io }
    }

    /// 除缺口坐标以外的全部可见状态；外面看不见时，洞的位置报法可以不同。
    fn state(&self) -> impl PartialEq + std::fmt::Debug {
        let mut view = self.site.view(TERM).unwrap();
        view.gaps.clear();
        let ports: Vec<_> = self.site.item_ports().collect();
        let power = self.site.power_ports(TERM);
        (view, ports, power, self.io.stock, self.io.got.clone())
    }
}

/// 四面跨在八个区块里的厂房，随机改墙与内部。`partitions` 为真时还会在内部砌墙。
fn cell(rng: &mut Rng, partitions: bool) -> (BlockPos, BlockId) {
    loop {
        let axis = |rng: &mut Rng, hi: i32| rng.below(hi as u64 + 2) as i32 - 1;
        let pos = p(axis(rng, 5), axis(rng, 3), axis(rng, 5));
        if pos == TERM {
            continue;
        }
        let inside = (0..5).contains(&pos.x) && (0..3).contains(&pos.y) && (0..5).contains(&pos.z);
        let block = match (inside, partitions) {
            (true, false) => rng.pick(&[AIR, TOOL]),
            (true, true) => rng.pick(&[AIR, TOOL, WALL]),
            // 洞少一些，否则大半时间都在漏。
            (false, _) => match rng.below(4) {
                0 => WALL,
                1 => FILTER,
                2 => rng.pick(&[AIR, DOOR_SHUT, DOOR_OPEN]),
                _ => rng.pick(&[IN, POWER, OUT]),
            },
        };
        return (pos, block);
    }
}

fn play(seed: u64, partitions: bool, mut check: impl FnMut(&Side, &Side, u32)) {
    let mut rng = Rng(seed);
    let (mut away, mut twin) = (Side::new(), Side::new());
    let mut holes = Vec::new();
    for step in 0..300 {
        match rng.below(6) {
            0 | 1 => {
                let c = ChunkPos::new(
                    coord(rng.below(2) as i32 - 1),
                    coord(rng.below(2) as i32 - 1),
                    coord(rng.below(2) as i32 - 1),
                );
                match away.world.1.iter().position(|&x| x == c) {
                    Some(i) => {
                        away.world.1.remove(i);
                        // 一半的时候事件被宿主滤掉。
                        if rng.below(2) == 0 {
                            let event = WorldEvent::ChunkLoaded(c);
                            away.site.on_events(&away.world, &[event]);
                        }
                    }
                    None => away.world.1.push(c),
                }
            }
            2 | 3 => {
                let (pos, block) = cell(&mut rng, partitions);
                if away.world.1.contains(&pos.chunk()) {
                    continue;
                }
                if block == AIR {
                    holes.push(pos);
                }
                for side in [&mut away, &mut twin] {
                    side.world.set(&mut side.site, pos, block);
                }
            }
            4 => {
                // 补洞，好让厂房多数时间成形。
                let absent = &away.world.1;
                let Some(i) = holes.iter().position(|h| !absent.contains(&h.chunk())) else {
                    continue;
                };
                let pos = holes.remove(i);
                let shell = !(0..5).contains(&pos.x)
                    || !(0..3).contains(&pos.y)
                    || !(0..5).contains(&pos.z);
                if shell {
                    for side in [&mut away, &mut twin] {
                        side.world.set(&mut side.site, pos, WALL);
                    }
                }
            }
            _ => {
                let n = rng.below(8);
                away.io.stock += n;
                twin.io.stock += n;
            }
        }
        let ms = 50 * (1 + rng.below(200));
        for side in [&mut away, &mut twin] {
            side.site.on_events(&side.world, &[]);
            run(&side.world, &mut side.site, &mut side.io, ms);
        }
        check(&away, &twin, step);
    }
}

#[test]
fn a_hall_whose_chunks_come_and_go_matches_one_that_never_unloads() {
    let (mut formed, mut leaking, mut made) = (0, 0, 0);
    for seed in 0..20 {
        play(seed, false, |away, twin, step| {
            assert_eq!(away.state(), twin.state(), "种子 {seed} 第 {step} 步");
            if !away.world.1.is_empty() {
                let up = away.site.view(TERM).unwrap().formed;
                formed += u32::from(up);
                leaking += u32::from(!up);
            }
        });
    }
    play(1, false, |away, _, _| made = away.io.got.values().sum());
    assert!(
        formed > 500 && leaking > 200 && made > 0,
        "{formed} {leaking} {made}"
    );
}

/// 内部还会砌墙隔断时：拆掉隔墙可能通向没载入的空间，那时按漏处理，绝不比孪生厂房多得好处；
/// 区块齐了，成形与设备就一致。
#[test]
fn partitions_never_make_a_partly_loaded_hall_better_than_it_is() {
    for seed in 0..20 {
        play(seed, true, |away, twin, step| {
            let (a, b) = (away.site.view(TERM).unwrap(), twin.site.view(TERM).unwrap());
            let at = format!("种子 {seed} 第 {step} 步");
            assert!(b.formed || !a.formed, "{at}");
            assert!(a.cleanliness <= b.cleanliness, "{at}");
            if away.world.1.is_empty() {
                assert_eq!((a.formed, a.missing), (b.formed, b.missing), "{at}");
                if a.formed {
                    assert_eq!(a.devices, b.devices, "{at}");
                }
            }
        });
    }
}

/// 一格一格改出来的状态，与照着同一个世界从头检一遍的相同。
#[test]
fn edits_add_up_to_the_same_hall_as_a_fresh_look() {
    let mut compared = 0;
    for seed in 0..40 {
        let mut rng = Rng(seed);
        let mut side = Side::new();
        for _ in 0..60 {
            let (pos, block) = cell(&mut rng, true);
            side.world.set(&mut side.site, pos, block);
            run(&side.world, &mut side.site, &mut side.io, 50);
            let mut fresh = PlantSite::new(catalog());
            let placed = WorldEvent::BlockChanged {
                pos: TERM,
                old: AIR,
                new: TERMINAL,
            };
            fresh.on_events(&side.world, &[placed]);
            run(&side.world, &mut fresh, &mut Io::default(), 50);
            let look = |site: &PlantSite| {
                let v = site.view(TERM).unwrap();
                v.formed.then(|| {
                    let ports: Vec<_> = site.item_ports().collect();
                    let doors = v.open_doors;
                    (
                        v.missing,
                        v.devices,
                        v.demand,
                        doors,
                        ports,
                        site.power_ports(TERM),
                    )
                })
            };
            let (kept, new) = (look(&side.site), look(&fresh));
            assert_eq!(kept, new, "种子 {seed}，改 {pos:?} 为 {block:?} 之后");
            compared += u32::from(kept.is_some());
        }
    }
    assert!(compared > 500, "只比了 {compared} 次成形的厂房");
}
