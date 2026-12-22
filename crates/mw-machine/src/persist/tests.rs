//! 存档字节往返。
use super::*;

struct NoNames;
impl ItemNames for NoNames {
    fn name(&self, _: crate::recipe::ItemId) -> Option<String> {
        None
    }
    fn id(&self, _: &str) -> Option<crate::recipe::ItemId> {
        None
    }
}

#[test]
fn a_waiting_turn_survives_the_bytes() {
    let mut state = crate::Machine::new(
        0,
        1,
        mw_power::Port {
            node: 0,
            tier: 0,
            width: 1,
            seq: 0,
        },
        crate::Inventory::new(1),
        crate::Inventory::new(1),
    )
    .capture();
    for class in [
        PowerClass::Protected,
        PowerClass::Normal,
        PowerClass::Background,
    ] {
        state.turn = Turn {
            class,
            waited_ms: Some(7),
        };
        let bytes = encode_machine(&state, &NoNames);
        assert_eq!(decode_machine(&bytes, &NoNames).unwrap().turn, state.turn);
    }
}
