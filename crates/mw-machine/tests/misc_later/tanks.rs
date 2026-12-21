use super::entry;
use mw_machine::industry_misc::tank::{CompartmentTank, TankError};
use mw_machine::industry_misc_later::fluid::*;

#[test]
fn one_port_reaches_every_cell_and_picks_by_fluid() {
    assert!(MultiPort::new(0).is_none() && MultiPort::new(5).is_none());
    let port = MultiPort::new(2).unwrap();
    assert_eq!(port.block_id(), "base:port_fluid_multi_t2");
    let mut tank = CompartmentTank::with_capacity(3, 1_000);
    assert_eq!(port.store(&mut tank, "water", 400), Ok(0));
    assert_eq!(port.store(&mut tank, "acid", 300), Ok(1));
    // Water again goes to the water cell, not a new one.
    assert_eq!(port.store(&mut tank, "water", 500), Ok(0));
    // It no longer fits in cell 0, so a free cell takes it.
    assert_eq!(port.store(&mut tank, "water", 200), Ok(2));
    assert_eq!(tank.volumes(0), Some((900, 0)));
    assert_eq!(tank.fluid(1), Some("acid"));
    assert_eq!(tank.fluid(2), Some("water"));
    // All cells are bound: a fourth fluid has no cell.
    assert_eq!(port.store(&mut tank, "oil", 1), Err(TankError::NoRoom));
}

#[test]
fn taking_a_fluid_drains_its_cells_in_order() {
    let port = MultiPort::new(1).unwrap();
    let mut tank = CompartmentTank::with_capacity(3, 1_000);
    port.store(&mut tank, "water", 900).unwrap();
    port.store(&mut tank, "acid", 300).unwrap();
    port.store(&mut tank, "water", 200).unwrap();
    // 1,100 ml of water in two cells; asking for 1,000 takes 900 then 100.
    assert_eq!(port.take(&mut tank, "water", 1_000), 1_000);
    assert_eq!(tank.volumes(0), Some((0, 0)));
    assert_eq!(tank.volumes(2), Some((100, 0)));
    // Asking for more than is left gives what is left; acid is untouched.
    assert_eq!(port.take(&mut tank, "water", 500), 100);
    assert_eq!(port.take(&mut tank, "water", 500), 0);
    assert_eq!(tank.volumes(1), Some((300, 0)));
    assert_eq!(port.take(&mut tank, "steam", 10), 0);
}

#[test]
fn venting_oxygen_is_its_own_loss() {
    let mut loss = VentLoss::default();
    let mut tank = 500u64;
    assert_eq!(loss.vent(&mut tank, 200), 200);
    assert_eq!(loss.vent(&mut tank, 900), 300);
    assert_eq!((tank, loss.vented_ml()), (0, 500));
    for t in 1..=4u8 {
        assert_eq!(entry(&format!("base:port_fluid_multi_t{t}"))["tier"], t);
    }
}
