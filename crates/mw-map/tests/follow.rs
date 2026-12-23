//! 边走边更新的地图必须与整张重画逐像素相同。

use mw_coord::coord;
use mw_map::{render, Column, FollowMap, Image, MapCache, Viewport};

/// 可复现的伪随机数。
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: i32) -> i32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as i32
    }
}

fn column(r: &mut Rng) -> Column {
    Column {
        height: r.below(12),
        color: [r.below(256) as u8, r.below(256) as u8, r.below(256) as u8],
        water: (r.below(20) - 10).max(0) as u8,
    }
}

fn whole(cache: &MapCache, at: (f32, f32), size: (u32, u32)) -> Image {
    render(cache, &Viewport::new(at, 1.0, size))
}

/// 随机走动、瞬移、改列、换缓存。`shown` 是最近一次交出的图像，也就是屏幕上那张。
fn run(seed: u64, size: (u32, u32)) {
    let mut r = Rng(seed * 0x9E37_79B9 + 1);
    let mut cache = MapCache::default();
    let mut map = FollowMap::new(size);
    let mut at = (0.0f32, 0.0f32);
    let mut shown = None;
    let (mut kept, mut sent) = (0, 0);
    for step in 0..400 {
        match r.below(40) {
            // 瞬移，落点跨区域边界和负坐标。
            0 => at = (r.below(600) as f32 - 300.0, r.below(600) as f32 - 300.0),
            1 => {
                cache = MapCache::default();
                map.invalidate();
            }
            2..=9 => {}
            // 四分之一格为单位走，覆盖停在格内不同位置的情形。
            _ => {
                at.0 += (r.below(13) - 6) as f32 * 0.25;
                at.1 += (r.below(13) - 6) as f32 * 0.25;
            }
        }
        let mut changed = Vec::new();
        for _ in 0..[0, 0, 1, 60][r.below(4) as usize] {
            // 范围比画面略大：画面外的列也会影响边上的明暗。
            let near = |c: f32, len: u32, r: &mut Rng| {
                c.floor() as i32 + r.below(len as i32 + 6) - len as i32 / 2 - 3
            };
            let (x, z) = (near(at.0, size.0, &mut r), near(at.1, size.1, &mut r));
            if cache.insert(coord(x), coord(z), column(&mut r)) {
                changed.push((coord(x), coord(z)));
            }
        }
        map.patch(&cache, &changed);
        // 有时好几步才画一次，相当于小地图没显示。
        if r.below(4) == 0 {
            continue;
        }
        match map.follow(&cache, at) {
            Some(img) => {
                shown = Some(img.clone());
                sent += 1;
            }
            None => kept += 1,
        }
        assert!(
            shown.as_ref() == Some(&whole(&cache, at, size)),
            "seed {seed} step {step} at {at:?}"
        );
    }
    assert!(kept > 5 && sent > 50, "两种情形都要走到：{kept} {sent}");
}

#[test]
fn matches_a_whole_redraw_after_any_walk_and_change() {
    for seed in 0..12 {
        run(seed, (24, 24));
        run(seed, (17, 9));
    }
}

#[test]
fn nothing_is_sent_while_the_picture_stays_the_same() {
    let mut cache = MapCache::default();
    let mut map = FollowMap::new((16, 16));
    assert!(map.follow(&cache, (0.0, 0.0)).is_some(), "第一次总要交出");
    assert!(map.follow(&cache, (0.4, 0.4)).is_none(), "没跨过像素");
    let c = column(&mut Rng(7));
    cache.insert(100, 100, c);
    map.patch(&cache, &[(100, 100)]);
    assert!(map.follow(&cache, (0.0, 0.0)).is_none(), "画面外的改动");
    cache.insert(3, 3, c);
    map.patch(&cache, &[(3, 3)]);
    assert!(map.follow(&cache, (0.0, 0.0)).is_some());
    map.invalidate();
    assert!(map.follow(&cache, (0.0, 0.0)).is_some(), "作废后重交");
}

#[test]
fn far_jumps_do_not_overflow() {
    let mut map = FollowMap::new((8, 8));
    let cache = MapCache::default();
    for x in [-2.0e9, 2.0e9, 0.0] {
        assert_eq!(map.follow(&cache, (x, -x)).map(|i| i.rgba.len()), Some(256));
    }
}
