//! 联机准星指着箱子：记下要问哪一只。

use super::tests::remote;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos};

#[test]
fn looking_at_a_chest_asks_for_it_and_shows_what_arrives() {
    let mut game = remote();
    let chest = game.registry.lookup("base:chest").unwrap();
    let at = BlockPos::new(2, 3, 3);
    let mut chunk = Chunk::default();
    chunk.set(at.local(), chest);
    game.apply_remote_chunk(ChunkPos::new(0, 0, 0), chunk);
    game.want_looked(at, chest);
    assert_eq!(game.take_looked_chest(), Some(at));
    assert_eq!(game.take_looked_chest(), None);
}

#[cfg(feature = "factory")]
#[test]
fn tank_contents_from_the_server_show_on_the_card() {
    use mw_factory_host::{TankCell, TankWindow};
    let mut game = remote();
    let at = BlockPos::new(2, 3, 3);
    let cell = TankCell {
        fluid: Some("water".into()),
        amount: 1500,
        capacity: 8000,
    };
    let data = TankWindow {
        rev: 1,
        at: 0,
        cells: vec![cell],
    }
    .encode();
    assert!(game.factory_tank_lines(at).is_empty());
    game.install_looked_machine(at, Some(&data));
    assert_eq!(game.factory_tank_lines(at).len(), 1);
    game.install_looked_machine(at, None);
    assert!(game.factory_tank_lines(at).is_empty());
}

#[cfg(feature = "factory")]
#[test]
fn storage_charge_from_the_server_shows_on_the_card() {
    use mw_factory_host::StorageCard;
    let mut game = remote();
    let at = BlockPos::new(2, 3, 3);
    let card = StorageCard {
        stored: 1000,
        capacity: 50_000,
        charge_rate: 2,
        discharge_rate: 0,
    };
    assert_eq!(StorageCard::decode(&card.encode()), Ok(card));
    game.install_looked_machine(at, Some(&card.encode()));
    assert_eq!(game.factory_power_lines(at).len(), 2);
}
