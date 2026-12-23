//! 联机远景：服务端给了种子才有，没给就照旧没有。

use super::tests::remote;

#[test]
fn far_terrain_needs_the_seed_from_the_server() {
    let mut game = remote();
    assert!(game.far_terrain().is_none());
    game.set_remote_far(Some((42, 1, true)));
    let far = game.far_terrain().unwrap();
    assert_eq!(far.column(900, -1300).1, "base:grass");
    game.set_remote_far(None);
    assert!(game.far_terrain().is_none());
}
