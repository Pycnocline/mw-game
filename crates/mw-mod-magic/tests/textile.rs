use mw_mod_magic::{EnrichView, SewingView};
use mw_runtime::sites::supply_link::Needs;
use mw_runtime::sites::world_link::Stocked;
use mw_runtime::sites::Site;

#[test]
fn sewing_consumes_cloth_and_ships_the_garment() {
    let mut table = SewingView::place(&[]).unwrap();
    table.edit("store", &["cloth", "12"]).unwrap();
    table.edit("sew", &["jacket"]).unwrap();
    table.edit("sew", &["hood"]).unwrap();
    assert!(table.edit("sew", &["hood"]).is_err());
    assert_eq!(
        table.stock(),
        [("work_hood_t1".into(), 1), ("work_jacket_t1".into(), 1)]
    );
    table.edit("unload", &["work_hood_t1", "1"]).unwrap();
    assert_eq!(SewingView::decode(&table.encode()).unwrap(), table);
}

#[test]
fn leftover_cloth_can_be_withdrawn() {
    let mut table = SewingView::place(&[]).unwrap();
    table.edit("store", &["cloth", "5"]).unwrap();
    assert_eq!(table.held(), [("cloth".into(), 5)]);
    table.edit("withdraw", &[]).unwrap();
    assert_eq!(table.cloth, 0);
    assert_eq!(table.stock(), [("cloth".into(), 5)]);
}

#[test]
fn enrichment_takes_four_rigid_per_ore() {
    let mut table = EnrichView::place(&[]).unwrap();
    table.edit("store", &["iron_ore", "3"]).unwrap();
    assert_eq!(table.need(), Some(("rigid".into(), 12)));
    assert_eq!(table.accepts("copper_ore"), 0);
    assert!(table.edit("fill", &["flow", "4"]).is_err());
    let taken = table.edit("fill", &["rigid", "9"]).unwrap();
    assert_eq!(taken, 9u32.to_le_bytes());
    assert_eq!(table.stock(), [("ore_cluster_iron".into(), 2)]);
    assert_eq!(table.need(), Some(("rigid".into(), 3)));
    assert_eq!(EnrichView::decode(&table.encode()).unwrap(), table);
    table.edit("withdraw", &[]).unwrap();
    assert_eq!(table.queue, None);
    assert_eq!(
        table.stock(),
        [("iron_ore".into(), 1), ("ore_cluster_iron".into(), 2)]
    );
}
