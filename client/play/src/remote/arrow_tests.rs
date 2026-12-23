//! 联机流向扳手：点管线发设置，点别的不管。

use super::tests::remote;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Chunk, ChunkPos};

#[test]
fn a_wrench_click_on_a_remote_pipe_names_the_facing_side() {
    let mut game = remote();
    let pipe = game.registry.lookup("base:pipe").unwrap();
    let stone = game.registry.lookup("base:stone").unwrap();
    let at = BlockPos::new(4, 3, 3);
    let mut chunk = Chunk::default();
    chunk.set(at.local(), pipe);
    for step in [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]] {
        chunk.set(at.offset(step).local(), stone);
    }
    game.apply_remote_chunk(ChunkPos::new(0, 0, 0), chunk);
    let (spec, _) = game.remote_arrow(at, false).unwrap();
    assert!(
        mw_factory_host::parse_arrow(&spec).is_some_and(|s| s.is_some()),
        "{spec}"
    );
    assert_eq!(game.remote_arrow(at, true).unwrap().0, "arrow:none");
    assert_eq!(game.remote_arrow(at.offset([1, 0, 0]), false), None);
}

#[test]
fn a_labeler_reads_the_marks_sent_by_the_server() {
    let mut game = remote();
    assert_eq!(game.tag_look(4), Default::default());
    let look = mw_factory_host::TagLook {
        name: "进料".into(),
        icon: None,
        color: None,
    };
    let mut marks = mw_factory_host::WorkshopMarks::default();
    marks.labels.looks = vec![(4, look.clone())];
    game.set_remote_marks(marks);
    assert_eq!(game.tag_look(4), look);
    assert!(game.remote_label(BlockPos::new(4, 3, 3), 4, &look));
}

#[test]
fn cuts_sent_by_the_server_come_and_go_with_each_reply() {
    let mut game = remote();
    let at = BlockPos::new(4, 3, 3);
    game.apply_remote_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    let marks = mw_factory_host::WorkshopMarks {
        cuts: vec![([4, 3, 3], 1)],
        ..Default::default()
    };
    game.set_remote_marks(marks);
    assert_eq!(game.dim.streamer.world().cut_faces(at), 1);
    game.set_remote_marks(Default::default());
    assert_eq!(game.dim.streamer.world().cut_faces(at), 0);
}
