//! 区块里的灯：发光方块在哪里、多亮、什么颜色。随网格一起交给后端，给灯投影子和上色用。
use mw_world::{BlockAccess, BlockPos, BlockRegistry, ChunkPos, LocalPos};

/// 发光方块按边长这么多格的小块归拢。
const CELL: usize = 4;
/// 一个小块里不超过这么多个发光方块时各算一盏，再多就合成一盏：
/// 岩浆湖之类不会把清单撑爆，挨着的两支火把也不会合到中间的墙里。
const APART: usize = 2;

/// 嵌着的灯从中心往外挪多少格：刚好露出表面，照得到它嵌着的那面墙或地。
const OUT: f32 = 0.65;

/// 一盏灯。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    /// 世界坐标。一般在方块中心；整格的灯嵌在墙里、地里时挪到露出来的那一面外边，见 `shown_sides`。
    pub at: [f32; 3],
    /// 光的颜色（显示编码），白色表示没有特意指定。
    pub color: [u8; 3],
    /// 发光强度，1 到 15，也是照得到的格数。
    pub level: u8,
}

/// 区块 `pos` 里的灯。没有发光方块的区块只看一眼调色板。`world` 要带着相邻的区块。
pub fn lamps_in(world: &dyn BlockAccess, pos: ChunkPos, registry: &dyn BlockRegistry) -> Vec<Lamp> {
    let Some(chunk) = world.chunk_ref(pos) else {
        return Vec::new();
    };
    if !chunk.palette().iter().any(|&id| registry.emission(id) > 0) {
        return Vec::new();
    }
    let edge = 16 / CELL;
    let mut cells = vec![Vec::new(); edge * edge * edge];
    for i in 0..16usize.pow(3) {
        let [x, y, z] = [i % 16, i / 256, i / 16 % 16];
        let id = chunk.get(LocalPos::new(x as u8, y as u8, z as u8));
        let level = registry.emission(id);
        if level == 0 {
            continue;
        }
        let at = pos.origin().offset([x as i32, y as i32, z as i32]);
        let places = if registry.is_opaque(id) {
            shown_sides(world, at, registry)
        } else {
            vec![[0.; 3]]
        };
        let block = [at.x, at.y, at.z];
        let cell = &mut cells[x / CELL + (z / CELL + y / CELL * edge) * edge];
        cell.extend(places.into_iter().map(|out| {
            let lamp = Lamp {
                at: [0, 1, 2].map(|a| block[a] as f32 + 0.5 + out[a]),
                color: registry.emission_color(id),
                level,
            };
            (out, lamp)
        }));
    }
    // 朝不同方向露着的分开合，地板上下两面都有光时不会只剩一面。只要有一个没嵌着，
    // 这一片就是立着或悬着的，都按中心算。
    cells
        .iter_mut()
        .flat_map(|cell| {
            if cell.iter().any(|(out, _)| *out == [0.; 3]) {
                for (out, lamp) in cell.iter_mut() {
                    lamp.at = [0, 1, 2].map(|a| lamp.at[a] - out[a]);
                    *out = [0.; 3];
                }
                cell.dedup();
            }
            cell.sort_by_key(|(out, _)| out.map(|v| (v * 100.) as i32));
            cell.chunk_by(|a, b| a.0 == b.0)
                .flat_map(|side| {
                    let lamps: Vec<Lamp> = side.iter().map(|&(_, lamp)| lamp).collect();
                    if lamps.len() > APART {
                        vec![merged(&lamps)]
                    } else {
                        lamps
                    }
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// 整格的灯 `at` 光从哪几处发出，相对方块中心。六面里至少四面挡住才算嵌着，从露出来的那面外边发光；
/// 嵌在地板里、上下两面都露着的，两边各算一盏。摆在地上的灯四周都亮，就在中心。
/// 拐角处露着相邻两面时只挪一个方向，先上下后左右，不会挪进旁边的方块里。
fn shown_sides(
    world: &dyn BlockAccess,
    at: BlockPos,
    registry: &dyn BlockRegistry,
) -> Vec<[f32; 3]> {
    let step = |axis: usize, by: i32| [0, 1, 2].map(|a| if a == axis { by } else { 0 });
    let open = |axis: usize, by: i32| {
        let id = world.block(at.offset(step(axis, by)));
        !id.is_some_and(|id| registry.is_opaque(id))
    };
    let sides: Vec<_> = [1, 0, 2]
        .into_iter()
        .flat_map(|axis| [(axis, 1), (axis, -1)])
        .filter(|&(axis, by)| open(axis, by))
        .collect();
    let out = |&(axis, by): &(usize, i32)| step(axis, by).map(|v| v as f32 * OUT);
    match sides.as_slice() {
        [one] => vec![out(one)],
        [one, two] if one.0 == two.0 => vec![out(one), out(two)],
        [one, _] => vec![out(one)],
        _ => vec![[0.; 3]],
    }
}

/// 合成一盏：取最亮的那种，放在离平均位置最近的发光方块上，不会落进别的方块里。
fn merged(cell: &[Lamp]) -> Lamp {
    let middle = [0, 1, 2].map(|a| cell.iter().map(|l| l.at[a]).sum::<f32>() / cell.len() as f32);
    let away = |l: &Lamp| (0..3).map(|a| (l.at[a] - middle[a]).powi(2)).sum::<f32>();
    let brightest = cell.iter().map(|l| l.level).max().unwrap_or(0);
    cell.iter()
        .filter(|l| l.level == brightest)
        .min_by(|a, b| away(a).total_cmp(&away(b)))
        .copied()
        .expect("小块里至少有一盏灯")
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{BlockDef, Chunk, Registry, World, AIR};

    fn lit(blocks: &[([i32; 3], &str)]) -> Vec<Lamp> {
        let mut r = Registry::new();
        r.register(BlockDef::solid("base:stone", 1)).unwrap();
        r.register(BlockDef {
            emission: 14,
            ..BlockDef::solid("base:torch", 2)
        })
        .unwrap();
        r.register(BlockDef {
            emission: 9,
            emission_color: [40, 255, 60],
            ..BlockDef::solid("base:green", 3)
        })
        .unwrap();
        let mut w = World::new();
        let pos = ChunkPos::new(-1, 2, 0);
        w.insert_chunk(pos, Chunk::filled(AIR));
        for &(at, name) in blocks {
            w.set_block(pos.origin().offset(at), r.lookup(name).unwrap());
        }
        lamps_in(&w, pos, &r)
    }

    #[test]
    fn lamps_carry_their_place_colour_and_level() {
        let found = lit(&[
            ([1, 2, 3], "base:torch"),
            ([9, 9, 9], "base:green"),
            ([5, 5, 5], "base:stone"),
        ]);
        assert_eq!(found.len(), 2);
        assert_eq!((found[0].at, found[0].level), ([-14.5, 34.5, 3.5], 14));
        assert_eq!((found[1].color, found[1].level), ([40, 255, 60], 9));
        assert!(lit(&[([5, 5, 5], "base:stone")]).is_empty());
    }

    #[test]
    fn a_lamp_sunk_in_a_floor_shines_from_its_open_side() {
        // 四周和底下都是石头，只有顶面露着。
        let around = [[1, 0, 1], [0, 1, 1], [2, 1, 1], [1, 1, 0], [1, 1, 2]];
        let mut blocks: Vec<_> = around.map(|at| (at, "base:stone")).into();
        blocks.push(([1, 1, 1], "base:green"));
        assert_eq!(lit(&blocks)[0].at, [-14.5, 33.5 + OUT, 1.5]);
        // 底下挖空了，两边各一盏。
        let hollow = lit(&blocks[1..])
            .iter()
            .map(|l| l.at[1])
            .collect::<Vec<_>>();
        assert_eq!(hollow, [33.5 - OUT, 33.5 + OUT]);
        // 摆在地上的不挪，顶上也盖住的也不挪。
        let stood = [([1, 0, 1], "base:stone"), ([1, 1, 1], "base:green")];
        assert_eq!(lit(&stood)[0].at, [-14.5, 33.5, 1.5]);
        blocks.push(([1, 2, 1], "base:stone"));
        assert_eq!(lit(&blocks)[0].at, [-14.5, 33.5, 1.5]);
    }

    #[test]
    fn a_pool_of_light_becomes_one_lamp_inside_the_pool() {
        let pool: Vec<_> = (0..16).map(|i| ([i % 4, 0, i / 4], "base:torch")).collect();
        let found = lit(&pool);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].at[1], 32.5);
        // 两支挨着的不合并。
        assert_eq!(lit(&pool[..2]).len(), 2);
    }
}
