use super::*;
use mw_world::coord;

/// 逐格松弛到不动点的朴素算法，与分桶结果对照。
fn slow(land: &Land, at: Pos, strength: u32) -> BTreeMap<Pos, u32> {
    let mut best = BTreeMap::from([(at, strength)]);
    let mut open = vec![at];
    let mut costs = BTreeMap::new();
    while let Some(p) = open.pop() {
        let left = best[&p];
        for i in 0..27 {
            let d = [i % 3 - 1, i / 3 % 3 - 1, i / 9 - 1];
            let far = d.iter().map(|v| v * v).sum::<i32>() as u32;
            let q = [p[0] + coord(d[0]), p[1] + coord(d[1]), p[2] + coord(d[2])];
            if far == 0 || land.cell(q).is_none() {
                continue;
            }
            let chunk = q.map(|v| v >> 4);
            let page = costs.entry(chunk).or_insert_with(|| {
                let mut cells = Box::new([Cell::AIR; 4096]);
                land.chunk(chunk, &mut cells);
                crate::page::Page::new(chunk, cells)
            });
            let cost = u32::from(page.cost[crate::page::index(q)]) * (3 + 2 * far) / 5;
            if cost < left && left - cost > best.get(&q).copied().unwrap_or(0) {
                best.insert(q, left - cost);
                open.push(q);
            }
        }
    }
    best
}

#[test]
fn matches_a_plain_relaxation() {
    let mut land = Land::new(16);
    for y in -4..6 {
        for z in -3..4 {
            land.over.insert([2, y, z], Cell::HARD);
            land.over.insert([-2, y, z], DIRT);
        }
    }
    let at = [0, 0, 0];
    land.charge(&[at]);
    let mut s = fire(&land, &[at]);
    let out = s.advance(&land, STEP_MS).remove(0);
    land.over.insert(at, Cell::AIR);
    let want = slow(&land, at, 70);
    let broken: Vec<Pos> = want
        .keys()
        .copied()
        .filter(|&p| land.cell(p).unwrap().kind == CellKind::Breakable)
        .collect();
    assert_eq!(out.broken, broken);
    let wave = s.wave.as_ref().unwrap();
    for (p, v) in want {
        assert_eq!(wave.felt(p).map(|f| u32::from(f.0)), Some(v), "{p:?}");
    }
}

/// 炸不坏的墙后面不受伤，绕得过去的地方才会。
#[test]
fn a_closed_shell_of_hard_blocks_contains_the_blast() {
    let mut land = Land::new(32);
    let at = [0, 8, 0];
    for p in cube(5, [-2, 6, -2]) {
        if (0..3).any(|a| (p[a] - at[a]).abs() == 2) {
            land.over.insert(p, Cell::HARD);
        }
    }
    land.over.insert([5, 8, 0], DIRT);
    land.charge(&[at]);
    let mut s = fire(&land, &[at]);
    assert_eq!(land.run(&mut s, STEP_MS).0, 0);
    // 开一个洞，外面的土块就挨炸了。
    land.over.insert([2, 8, 0], Cell::AIR);
    land.charge(&[at]);
    let mut s = fire(&land, &[at]);
    land.run(&mut s, STEP_MS);
    assert_eq!(land.cell([5, 8, 0]), Some(Cell::AIR));
}

#[test]
fn more_charges_dig_a_bigger_crater_and_stop_at_unloaded_chunks() {
    let dig = |n: i32, half: i32| {
        let mut land = Land::new(half);
        let sites = cube(n, [0, coord(-n), 0]);
        land.charge(&sites);
        let mut s = fire(&land, &sites);
        let (broken, fired, _) = land.run(&mut s, STEP_MS);
        assert_eq!(fired, sites.len());
        broken
    };
    let (one, many) = (dig(1, 32), dig(5, 32));
    assert!(one > 50 && many > one * 10, "{one} {many}");
    assert!(dig(5, 16) < many, "世界边缘外没有加载");
}
