use mw_claims::*;
use mw_world::BlockPos;
const START: BlockPos = BlockPos::new(0, 0, 0);
const HOME: BlockPos = BlockPos::new(9, -3, 13);
#[test]
fn interrupt_and_resume_cooldown() {
    let mut h = Homes::new();
    assert_eq!(h.begin(1, 0), Err(HomeError::NoHome));
    h.set_home(1, START);
    h.set_home(1, HOME);
    h.begin(1, 0).unwrap();
    assert_eq!(h.begin(1, 2), Err(HomeError::Busy));
    h.on_damage(1);
    assert_eq!(h.poll(1, 10000), HomeEvent::None);
    assert_eq!(h.cooldown_left_ms(1, 10000), 0);
    h.begin(1, 7000).unwrap();
    assert_eq!(h.poll(1, 16999), HomeEvent::None);
    let saved = h.to_bytes();
    for at in [17000, 30000] {
        let mut h = Homes::from_bytes(&saved).unwrap();
        assert_eq!(h.poll(1, at), HomeEvent::Teleport(HOME));
        assert_eq!(h.poll(1, at), HomeEvent::None);
        let bytes = h.to_bytes();
        for i in 0..bytes.len() {
            assert!(Homes::from_bytes(&bytes[..i]).is_err())
        }
        let mut h = Homes::from_bytes(&bytes).unwrap();
        h.set_home(1, START);
        assert_eq!(
            h.begin(1, 137000),
            Err(HomeError::Cooling {
                remaining_ms: 480000
            })
        );
        assert_eq!(h.begin(1, 617000), Ok(()));
        assert_eq!(h.poll(1, 627000), HomeEvent::Teleport(START));
    }
}
#[test]
fn changed_destination_and_clock_limit() {
    let mut h = Homes::default();
    h.set_home(1, START);
    h.begin(1, 0).unwrap();
    h.set_home(1, HOME);
    assert_eq!(h.poll(1, 10000), HomeEvent::None);
    assert_eq!(h.begin(1, u64::MAX - 1), Err(HomeError::TimeOverflow));
    let t = u64::MAX - HOME_COOLDOWN_MS - HOME_WARMUP_MS;
    h.begin(1, t).unwrap();
    assert_eq!(h.poll(1, u64::MAX), HomeEvent::Teleport(HOME));
    assert_eq!(h.cooldown_left_ms(1, u64::MAX), 0);
}
