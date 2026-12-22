//! 区块里的灯：发光方块在哪里、多亮、什么颜色。随网格一起交给后端，给灯投影子和上色用。
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, LocalPos};

/// 发光方块按边长这么多格的小块归拢。
const CELL: usize = 4;
/// 一个小块里不超过这么多个发光方块时各算一盏，再多就合成一盏：
/// 岩浆湖之类不会把清单撑爆，挨着的两支火把也不会合到中间的墙里。
const APART: usize = 2;

/// 一盏灯。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    /// 世界坐标，方块中心。
    pub at: [f32; 3],
    /// 光的颜色（显示编码），白色表示没有特意指定。
    pub color: [u8; 3],
    /// 发光强度，1 到 15，也是照得到的格数。
    pub level: u8,
}

/// `chunk` 里的灯。没有发光方块的区块只看一眼调色板。
pub fn lamps_in(chunk: &Chunk, pos: ChunkPos, registry: &dyn BlockRegistry) -> Vec<Lamp> {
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
        let BlockPos {
            x: bx,
            y: by,
            z: bz,
        } = pos.origin().offset([x as i32, y as i32, z as i32]);
        cells[x / CELL + (z / CELL + y / CELL * edge) * edge].push(Lamp {
            at: [bx, by, bz].map(|v| v as f32 + 0.5),
            color: registry.emission_color(id),
            level,
        });
    }
    cells
        .into_iter()
        .flat_map(|cell| {
            if cell.len() > APART {
                vec![merged(&cell)]
            } else {
                cell
            }
        })
        .collect()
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
    use mw_world::{BlockDef, Registry, World, AIR};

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
        let chunk = mw_world::BlockAccess::chunk_ref(&w, pos).unwrap();
        lamps_in(chunk, pos, &r)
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
    fn a_pool_of_light_becomes_one_lamp_inside_the_pool() {
        let pool: Vec<_> = (0..16).map(|i| ([i % 4, 0, i / 4], "base:torch")).collect();
        let found = lit(&pool);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].at[1], 32.5);
        // 两支挨着的不合并。
        assert_eq!(lit(&pool[..2]).len(), 2);
    }
}
