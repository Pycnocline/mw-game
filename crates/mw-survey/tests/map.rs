use mw_survey::*;
use mw_world::{BlockAccess, BlockId, BlockPos, AIR};

const STONE: BlockId = BlockId(20);
const LEAF: BlockId = BlockId(21);

#[derive(Default)]
struct Blocks {
    leaf: bool,
    gap: Option<BlockPos>,
}
impl BlockAccess for Blocks {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        if self.gap == Some(pos) {
            return None;
        }
        Some(if pos.y <= 70 {
            STONE
        } else if self.leaf && pos == BlockPos::new(2, 72, 4) {
            LEAF
        } else {
            AIR
        })
    }
}

#[test]
fn complete_tile_and_seen_only() {
    let mut w = Blocks::default();
    let color = |id| match id {
        STONE => Some(0x8888),
        LEAF => Some(0x07e0),
        _ => None,
    };
    let tile = |w: &Blocks, lo| summarize(w, [0, 0], 127, lo, &color);
    let flat = tile(&w, 0).unwrap();
    assert_eq!(flat.heights, [70; 256]);
    assert_eq!(flat.colors, [0x8888; 256]);
    w.leaf = true;
    let with_leaf = tile(&w, 0).unwrap();
    assert_eq!(with_leaf.heights[4 * 16 + 2], 72);
    assert_eq!(with_leaf.colors[4 * 16 + 2], 0x07e0);
    w.gap = Some(BlockPos::new(2, 71, 4));
    assert_eq!(tile(&w, 0), Some(with_leaf.clone()));
    let air = tile(&w, 80).unwrap();
    assert_eq!(air.heights, [79; 256]);
    assert_eq!(air.colors, [0; 256]);
    w.gap = Some(BlockPos::new(15, 85, 15));
    assert!(tile(&w, 0).is_none());
    let mut tiles = TileSave::default();
    tiles.tiles.insert((1, [0, 0]), with_leaf.clone());
    let mut save = SurveySave::default();
    assert!(save.visible_tile(&tiles, 1, [0, 0]).is_none());
    let seen = save.seen.entry(1).or_default();
    seen.mark_around([0, 0], 1);
    assert_eq!(seen.len(), 9);
    assert!(!seen.contains([2, 0]));
    assert!(seen.contains([-1, 1]));
    assert_eq!(save.visible_tile(&tiles, 1, [0, 0]), Some(&with_leaf));
    assert!(save.visible_tile(&tiles, 2, [0, 0]).is_none());
}

#[test]
fn waypoint_limits_team_and_deaths() {
    let mut book = Book::default();
    for i in 1..=4 {
        book.record_death([i; 3]);
    }
    assert_eq!(book.deaths(), &[[4; 3], [3; 3], [2; 3]]);
    for invalid in ["  ", "ab\ncd", &"点".repeat(25)] {
        assert_eq!(book.add(invalid, [0; 3], [0; 3]), Err(BookError::BadName));
    }
    let id = book.add("  基地  ", [3; 3], [-2; 3]).unwrap();
    assert_eq!(book.get(id).unwrap().name, "基地");
    assert!(book.team_visible().is_empty());
    book.set_team(id, true).unwrap();
    book.set_beam(id, false).unwrap();
    assert_eq!(book.team_visible(), [book.get(id).unwrap()]);
    assert!(!book.get(id).unwrap().beam);
    let mut last = id;
    for i in 1..256 {
        last = book.add(&"点".repeat(24), [2; 3], [i; 3]).unwrap();
    }
    assert_eq!(book.add("满", [0; 3], [0; 3]), Err(BookError::Full));
    book.remove(id).unwrap();
    assert_eq!(book.remove(id), Err(BookError::NoSuchId));
    assert!(book.add("新", [0; 3], [0; 3]).unwrap() > last);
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
