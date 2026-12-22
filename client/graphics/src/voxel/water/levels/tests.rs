use super::*;

fn pond(y: f32, size: f32) -> MeshPart {
    let corner = |x: f32, z: f32| ChunkVertex {
        pos: [x, y, z],
        normal: 2,
        u: 0,
        v: 0,
        tile: 0,
        block_light: 0,
        sky_light: 255,
        ao: 3,
        flags: flags::LIQUID | flags::FINE_UV,
    };
    MeshPart {
        vertices: vec![
            corner(0., 0.),
            corner(0., size),
            corner(size, size),
            corner(size, 0.),
        ],
        indices: vec![0, 1, 2, 0, 2, 3],
    }
}

#[test]
fn a_sea_is_livelier_than_a_pond_and_unloading_is_undone() {
    let mut levels = Levels::default();
    let sea: Vec<_> = (0..20)
        .flat_map(|x| (0..20).map(move |z| [x, 0, z]))
        .collect();
    sea.iter().for_each(|&k| levels.learn(k, &pond(4., 16.)));
    levels.learn([0, 1, 0], &pond(4., 9.));
    let seen = || [[0, 0, 0], [0, 1, 0]].into_iter();
    let [a, b, none] = levels.lively(seen(), None);
    assert!((a.0 - 3.9).abs() < 1e-3 && a.1 > 0.99, "{a:?}");
    assert!((b.0 - 19.9).abs() < 1e-3 && b.1 == STILL, "{b:?}");
    assert!(none.0 < -1e5);
    sea[1..].iter().for_each(|k| levels.forget(k));
    let [first, _, _] = levels.lively::<3>(seen(), None);
    assert_eq!(first.1, STILL);
    // 重复上传同一块不会越加越多。
    levels.learn(sea[0], &pond(4., 16.));
    assert_eq!(levels.totals[&id(3.9)], 256.);
}

#[test]
fn finds_the_drawn_surface_nearest_to_where_the_game_says_it_is() {
    let mut levels = Levels::default();
    // 顶面正好在区块分界上的水记在下面那个区块里。
    levels.learn([0, 0, 0], &pond(16., 16.));
    levels.learn([0, 1, 0], &pond(4., 16.));
    let near = |y| levels.over(Vec3::new(8., y, 8.)).map(id);
    assert_eq!(near(16.), Some(id(15.9)));
    assert_eq!(near(19.875), Some(id(19.9)));
    assert_eq!(near(24.), None);
    assert_eq!(levels.over(Vec3::new(20., 19.9, 8.)), None);
}

#[test]
fn keeps_the_two_largest_levels_below_the_eye_in_their_places() {
    let mut levels = Levels::default();
    levels.learn([0, 0, 0], &pond(4., 16.));
    levels.learn([1, 1, 0], &pond(4., 16.));
    let keys = || [[0, 0, 0], [1, 1, 0]].into_iter();
    let ids = |got: [Option<f32>; 2]| got.map(|h| h.map(id));
    let (low, high) = (Some(id(3.9)), Some(id(19.9)));
    // 高处的水面在视点之上，照不出倒影。
    let got = levels.choose(keys(), Vec3::new(8., 10., 8.), [None; 2]);
    assert_eq!(ids(got), [low, None]);
    // 升到两层之上，原来的一层位置不变。
    let above = Vec3::new(24., 26., 8.);
    assert_eq!(ids(levels.choose(keys(), above, got)), [low, high]);
    assert_eq!(ids(levels.choose(keys(), above, [None; 2])), [high, low]);
    // 盖在地下的水再近也让着露天的。
    let mut cave = pond(4., 16.);
    cave.vertices.iter_mut().for_each(|v| v.sky_light = 0);
    levels.learn([1, 1, 0], &cave);
    assert_eq!(ids(levels.choose(keys(), above, [None; 2]))[0], low);
    // 屋里的小水池就在脚边，墙外的大海挤不掉它。
    let mut indoor = Levels::default();
    let sea: Vec<_> = (0..16)
        .flat_map(|x| (2..18).map(move |z| [x, 0, z]))
        .collect();
    sea.iter().for_each(|&k| indoor.learn(k, &pond(4., 16.)));
    let mut pool = pond(4., 6.);
    pool.vertices.iter_mut().for_each(|v| v.sky_light = 0);
    indoor.learn([0, 1, 0], &pool);
    let all = sea.iter().copied().chain([[0, 1, 0]]);
    let got = ids(indoor.choose(all, Vec3::new(3., 22., -3.), [None; 2]));
    assert!(got.contains(&high) && got.contains(&low), "{got:?}");
    // 低不到半格的流水不另算一层。
    levels.learn([1, 1, 0], &MeshPart::default());
    levels.learn([1, 0, 0], &pond(3.9, 16.));
    let keys = || [[0, 0, 0], [1, 0, 0]].into_iter();
    assert!(levels.choose(keys(), above, [None; 2])[1].is_none());
}

#[test]
fn a_sea_beyond_the_loaded_chunks_keeps_its_waves_whatever_is_in_view() {
    let mut levels = Levels::default();
    levels.learn([0, 0, 0], &pond(4., 16.));
    let far = Some(FarSea {
        height: 3.9,
        area: 1e6,
    });
    for seen in [vec![], vec![[0, 0, 0]]] {
        let [sea, none] = levels.lively(seen.into_iter(), far);
        assert!(id(sea.0) == id(3.9) && sea.1 > 0.99, "{sea:?}");
        assert!(none.0 < -1e5);
    }
}

/// 换渲染原点后，记录要和在新原点下重新加载一遍的相同。
#[test]
fn shifting_the_origin_equals_loading_again() {
    let (mut moved, mut fresh) = (Levels::default(), Levels::default());
    for x in 0..3 {
        moved.learn([256 + x, 0, -250], &pond(4., 9.));
        fresh.learn([x, 0, 6], &pond(4., 9.));
    }
    moved.shift([256, -256]);
    assert_eq!(moved.sheets, fresh.sheets);
    assert_eq!(moved.known, fresh.known);
    moved.forget(&[1, 0, 6]);
    assert_eq!(moved.sheets.len(), 2);
}
