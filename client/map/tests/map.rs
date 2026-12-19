use mw_map::*;

struct Hills;

impl MapSource for Hills {
    fn column(&self, x: i32, z: i32, _: i32) -> Option<Column> {
        (x >= 0).then_some(Column {
            height: x + z,
            color: color_of("base:grass"),
            water: 0,
        })
    }
}

#[test]
fn scan_skips_unloaded_and_remembers() {
    let mut c = MapCache::default();
    assert_eq!(c.scan(&Hills, (0, 0), 0, 2, 100), 15);
    assert_eq!(c.get(1, 1).unwrap().height, 2);
    assert!(c.get(-1, 0).is_none());
    assert_eq!(
        c.scan(&Hills, (0, 0), 0, 2, 100),
        0,
        "nothing changed the second time"
    );
    struct Nothing;
    impl MapSource for Nothing {
        fn column(&self, _: i32, _: i32, _: i32) -> Option<Column> {
            None
        }
    }
    c.scan(&Nothing, (0, 0), 0, 2, 100);
    assert!(c.get(1, 1).is_some(), "explored columns survive unloading");
}

#[test]
fn scan_cursor_walks_the_whole_square_in_pieces() {
    let mut c = MapCache::default();
    for _ in 0..10 {
        c.scan(&Hills, (10, 10), 0, 3, 5);
    }
    assert_eq!(c.len(), 49);
}

#[test]
fn render_shades_relief_water_and_unknown() {
    let mut c = MapCache::default();
    c.scan(&Hills, (4, 4), 0, 4, 1000);
    let v = Viewport::new((4.0, 4.0), 1.0, (8, 8));
    let img = render(&c, &v);
    assert_eq!((img.width, img.height, img.rgba.len()), (8, 8, 256));
    let px = |x: usize, y: usize| &img.rgba[(y * 8 + x) * 4..][..3];
    assert_ne!(px(4, 4), [20, 24, 30]);
    let far = render(&c, &Viewport::new((500.0, 500.0), 1.0, (2, 2)));
    assert_eq!(&far.rgba[..4], &[20, 24, 30, 255]);

    struct Lake;
    impl MapSource for Lake {
        fn column(&self, _: i32, _: i32, _: i32) -> Option<Column> {
            Some(Column {
                height: 0,
                color: [120, 100, 80],
                water: 12,
            })
        }
    }
    let mut w = MapCache::default();
    w.scan(&Lake, (0, 0), 0, 2, 100);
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
fn waypoints_round_trip_and_survive_junk() {
    let mut w = Waypoints::default();
    w.home = Some([1, 2, 3]);
    assert!(w.add("Iron Cave", [10, 20, 30]));
    assert!(w.add("iron cave", [11, 21, 31]), "same name overwrites");
    assert!(!w.add("  ", [0, 0, 0]));
    assert_eq!(w.list().len(), 1);
    assert_eq!(w.find("IRON CAVE").unwrap().pos, [11, 21, 31]);
    let back = Waypoints::from_text(&w.to_text());
    assert_eq!(back, w);
    let junk = Waypoints::from_text("garbage\nhome x\nwp nopos\nwp A\t1 2 3\n");
    assert_eq!(junk.list().len(), 1);
    assert_eq!(junk.home, None);
    assert!(w.remove("iron cave") && !w.remove("iron cave"));
}

#[test]
fn cache_round_trips_through_bytes() {
    let mut c = MapCache::default();
    c.scan(&Hills, (5, -5), 0, 3, 100);
    let bytes = c.to_bytes();
    let back = MapCache::from_bytes(&bytes);
    assert_eq!(back.len(), c.len());
    assert_eq!(back.get(6, -4), c.get(6, -4));
    let torn = MapCache::from_bytes(&bytes[..bytes.len() - 5]);
    assert_eq!(torn.len(), c.len() - 1);
    assert!(MapCache::from_bytes(&[1, 2, 3]).is_empty());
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
