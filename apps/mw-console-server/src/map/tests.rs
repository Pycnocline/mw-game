use super::*;

struct Hills(Mutex<i32>, Option<FogMap>);
impl MapProvider for Hills {
    fn dimensions(&self) -> Vec<String> {
        vec!["overworld".into()]
    }
    fn column(&self, _: &str, x: i32, z: i32) -> Option<Column> {
        let h = *self.0.lock().unwrap();
        (x.abs() < 200 && z.abs() < 200).then_some(Column {
            height: h + x / 16,
            color: [96, 148, 64],
            water: 0,
        })
    }
    fn fog(&self, _: u64, _: &str) -> Option<FogMap> {
        self.1.clone()
    }
}

fn key(level: u8, tx: i32, tz: i32) -> TileKey {
    TileKey { level, tx, tz }
}

#[test]
fn serves_same_bytes_until_invalidated() {
    let p = Arc::new(Hills(Mutex::new(60), None));
    let s = MapService::new(p.clone(), 100);
    let a = s.tile(1, "overworld", key(0, 0, 0)).unwrap();
    assert_eq!(a.bytes, s.tile(1, "overworld", key(0, 0, 0)).unwrap().bytes);
    *p.0.lock().unwrap() = 80;
    assert_eq!(
        a.bytes,
        s.tile(1, "overworld", key(0, 0, 0)).unwrap().bytes,
        "cached until released"
    );
    s.invalidate_chunk("overworld", 0, 0);
    assert!(s.refresh(0) >= 1);
    let b = s.tile(1, "overworld", key(0, 0, 0)).unwrap();
    assert_ne!(a.etag, b.etag);
    assert_ne!(a.bytes, b.bytes);
    let (ups, last) = s.updates_since("overworld", 0);
    assert!(ups.iter().any(|u| u.key == key(0, 0, 0)));
    assert_eq!(s.updates_since("overworld", last).0.len(), 0);
}

#[test]
fn unknown_dimension_and_level_are_refused() {
    let s = MapService::new(Arc::new(Hills(Mutex::new(60), None)), 10);
    assert!(s.tile(1, "nether", key(0, 0, 0)).is_none());
    assert!(s.tile(1, "overworld", key(MAX_LEVEL + 1, 0, 0)).is_none());
    assert!(s.tile(1, "overworld", key(2, 0, 0)).is_some());
}

#[test]
fn unexplored_cells_carry_no_terrain() {
    let mut fog = FogMap::new();
    fog.explore(0, 0);
    let s = MapService::new(Arc::new(Hills(Mutex::new(60), Some(fog))), 10);
    let t = Tile::decode(&s.tile(1, "overworld", key(0, 0, 0)).unwrap().bytes).unwrap();
    assert_ne!(t.color[0], 0);
    assert_eq!(t.color[40 * 64 + 40], 0);
    assert_eq!(t.rel[40 * 64 + 40], 0);
}
