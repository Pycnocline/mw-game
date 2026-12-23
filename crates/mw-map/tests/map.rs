use mw_coord::{coord, Coord};
use mw_map::*;

struct Hills;

impl MapSource for Hills {
    fn column(&self, x: Coord, z: Coord, _: i32) -> Option<Column> {
        (x >= 0).then_some(Column {
            height: mw_coord::delta(x + z, 0),
            color: color_of("base:grass"),
            water: 0,
        })
    }
}

/// 以 `center` 为中心把整个方形读一遍。
fn explore(c: &mut MapCache, src: &dyn MapSource, center: (Coord, Coord), radius: i32) -> usize {
    let mut sweep = Sweep::new(radius);
    sweep.aim(center, 0);
    c.refresh(&mut sweep, src, usize::MAX).len()
}

#[test]
fn refresh_skips_unloaded_and_remembers() {
    let mut c = MapCache::default();
    assert_eq!(explore(&mut c, &Hills, (0, 0), 2), 15);
    assert_eq!(c.get(1, 1).unwrap().height, 2);
    assert!(c.get(-1, 0).is_none());
    assert_eq!(
        explore(&mut c, &Hills, (0, 0), 2),
        0,
        "nothing changed the second time"
    );
    struct Nothing;
    impl MapSource for Nothing {
        fn column(&self, _: Coord, _: Coord, _: i32) -> Option<Column> {
            None
        }
    }
    explore(&mut c, &Nothing, (0, 0), 2);
    assert!(c.get(1, 1).is_some(), "explored columns survive unloading");
}

#[test]
fn a_still_sweep_reads_nothing_and_moves_read_only_new_columns() {
    struct Count(std::cell::RefCell<Vec<(Coord, Coord)>>);
    impl MapSource for Count {
        fn column(&self, x: Coord, z: Coord, _: i32) -> Option<Column> {
            self.0.borrow_mut().push((x, z));
            Hills.column(x, z, 0)
        }
    }
    let (src, mut c, mut sweep) = (
        Count(Default::default()),
        MapCache::default(),
        Sweep::new(3),
    );
    let mut read = |sweep: &mut Sweep, budget| {
        c.refresh(sweep, &src, budget);
        let mut got = std::mem::take(&mut *src.0.borrow_mut());
        got.sort_unstable();
        got
    };
    sweep.aim((10, -10), 0);
    let whole: usize = (0..10).map(|_| read(&mut sweep, 5).len()).sum();
    assert_eq!((whole, sweep.pending()), (49, 0));
    sweep.aim((10, -10), 0);
    assert!(read(&mut sweep, 100).is_empty(), "静止时读 0 列");
    sweep.aim((11, -10), 0);
    let strip: Vec<_> = (-13..=-7).map(|z| (14, z)).collect();
    assert_eq!(read(&mut sweep, 100), strip);
    sweep.mark_area((12, -8), (99, -8));
    sweep.mark_area((13, -8), (13, -8));
    assert_eq!(read(&mut sweep, 100), [(12, -8), (13, -8), (14, -8)]);
    // 排着队时移走：离开的列让位给新进入的列，不重不漏。
    sweep.mark_all();
    sweep.aim((-500, 700), 0);
    let mut want: Vec<_> = (-503..=-497)
        .flat_map(|x| (697..=703).map(move |z| (x, z)))
        .collect();
    want.sort_unstable();
    assert_eq!(read(&mut sweep, 100), want);
}

#[test]
fn render_shades_relief_water_and_unknown() {
    let mut c = MapCache::default();
    explore(&mut c, &Hills, (4, 4), 4);
    let v = Viewport::new((4.0, 4.0), 1.0, (8, 8));
    let img = render(&c, &v);
    assert_eq!((img.width, img.height, img.rgba.len()), (8, 8, 256));
    let px = |x: usize, y: usize| &img.rgba[(y * 8 + x) * 4..][..3];
    assert_ne!(px(4, 4), [20, 24, 30]);
    let far = render(&c, &Viewport::new((500.0, 500.0), 1.0, (2, 2)));
    assert_eq!(&far.rgba[..4], &[20, 24, 30, 255]);

    struct Lake;
    impl MapSource for Lake {
        fn column(&self, _: Coord, _: Coord, _: i32) -> Option<Column> {
            Some(Column {
                height: 0,
                color: [120, 100, 80],
                water: 12,
            })
        }
    }
    let mut w = MapCache::default();
    explore(&mut w, &Lake, (0, 0), 2);
    let lake = render(&w, &Viewport::new((0.0, 0.0), 1.0, (2, 2)));
    assert!(lake.rgba[2] > lake.rgba[0], "deep water is blue");
}

#[test]
fn viewport_round_trips_and_zooms() {
    let v = Viewport::new((100.0, -50.0), 2.0, (200, 100));
    let (px, py) = v.to_pixel(110.0, -40.0);
    let (x, z) = v.to_world(px, py);
    assert!((x - 110.0).abs() < 1e-4 && (z + 40.0).abs() < 1e-4);
    assert_eq!(v.to_pixel(100.0, -50.0), (100.0, 50.0));
    assert!(v.contains(0.0, 0.0) && !v.contains(200.0, 0.0));
    assert_eq!(Viewport::zoomed(2.0, 1), 1.0);
    assert_eq!(Viewport::zoomed(2.0, -1), 4.0);
    assert_eq!(Viewport::zoomed(0.5, 3), 0.5);
    assert_eq!(Viewport::zoomed(16.0, -3), 16.0);
}

#[test]
fn palette_recognises_names() {
    assert_eq!(color_of("base:water"), color_of("water"));
    assert_ne!(color_of("base:sand"), color_of("base:red_sand"));
    assert_eq!(color_of("base:ore_iron"), color_of("base:ore_copper"));
    assert_eq!(color_of("machine:xyz"), [150, 150, 150]);
}

#[test]
fn changed_regions_round_trip_through_bytes() {
    let mut c = MapCache::default();
    explore(&mut c, &Hills, (coord(REGION), -5), 3);
    let changed = c.take_changed();
    let at: Vec<_> = changed.iter().map(|(p, _)| *p).collect();
    assert_eq!(at, [(0, -1), (1, -1)], "只有碰到的两个区域");
    assert!(c.take_changed().is_empty(), "没有新改动就没有要写的区域");
    let mut back = MapCache::default();
    for (p, r) in &changed {
        back.restore(*p, Region::from_bytes(&r.to_bytes()).unwrap());
    }
    assert_eq!(back.len(), 49);
    for x in REGION - 5..REGION + 5 {
        for z in -10..0 {
            assert_eq!(back.get(coord(x), z), c.get(coord(x), z));
        }
    }
    assert!(back.take_changed().is_empty(), "读回来的不算改动");
    c.insert(coord(REGION), -5, Hills.column(1, 1, 0).unwrap());
    assert_eq!(c.take_changed().len(), 1, "改一列只写一个区域");
    let bytes = changed[0].1.to_bytes();
    let torn = Region::from_bytes(&bytes[..bytes.len() - 5]).unwrap();
    assert_eq!(torn.len(), changed[0].1.len() - 1);
    assert!(Region::from_bytes(&[1, 2, 3]).is_none());
    assert!(
        Region::from_bytes(b"MWR1\xff\xff00000000").is_none(),
        "格号越界"
    );
}

#[test]
fn chat_coordinates_byte_ranges() {
    let text = "集合点 120 64 -35 见";
    let spans = parse_coords(text);
    assert_eq!(spans.len(), 1);
    let span = spans[0];
    assert_eq!(span.pos, [120, 64, -35]);
    assert_eq!(&text[span.start..span.end], "120 64 -35");
    let text = "集合(1, 2, 3) 到达 [ -3 4 5 ]";
    let spans = parse_coords(text);
    assert_eq!(spans.len(), 2);
    assert_eq!(spans[0].pos, [1, 2, 3]);
    assert_eq!(spans[1].pos, [-3, 4, 5]);
    assert_eq!(&text[spans[1].start..spans[1].end], "[ -3 4 5 ]");
    for s in [
        "12 34",
        "1.5 2 3",
        "1 2 3.4",
        "[1 2 3)",
        "9223372036854775808 2 3",
        "1,2,,3",
    ] {
        assert!(parse_coords(s).is_empty(), "{s}");
    }
}

#[test]
fn overlay_marker_stores_projection_fields() {
    let m = OverlayMarker::new(MarkerKind::Deposit, [16, 42, -8], [220, 140, 60], "铜矿");
    assert_eq!(m.kind, MarkerKind::Deposit);
    assert_eq!(m.pos, [16, 42, -8]);
    assert_eq!(m.color, [220, 140, 60]);
    assert_eq!(m.label, "铜矿");
}
