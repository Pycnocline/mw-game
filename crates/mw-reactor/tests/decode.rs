use mw_reactor::{enriched::*, fission::*, fusion::*, DecodeError};

fn damaged<T>(data: Vec<u8>, field: usize, decode: impl Fn(&[u8]) -> Result<T, DecodeError>) {
    for len in 0..data.len() {
        assert!(decode(&data[..len]).is_err());
    }
    for index in [0, 1, field] {
        let mut bad = data.clone();
        bad[index] = 255;
        assert!(decode(&bad).is_err());
    }
    let mut extra = data;
    extra.push(0);
    assert!(decode(&extra).is_err());
}

#[test]
fn malformed_saves_fail_before_simulation() {
    damaged(Core::new(Layout::default()).encode(), 2, Core::decode);
    damaged(Reactor::new(0, false).encode(), 2, Reactor::decode);
    let r = Recipe {
        in_a_ml: 10,
        in_b_ml: 10,
        time_ms: 2000,
        plasma_ml: 10,
    };
    damaged(Ring::new(0, r).encode(), 3, Ring::decode);
    damaged(PLASMA_TURBINE.encode(), 10, Turbine::decode);
    assert!(Ring::try_new(3, r).is_err());
    assert!(Ring::try_new(0, Recipe { time_ms: 0, ..r }).is_err());
}
