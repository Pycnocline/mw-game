use mw_payload::{PayloadError, Reader, Writer};

#[test]
fn fields_round_trip_and_short_input_is_reported() {
    let mut w = Writer::new();
    w.u8(7).u32(0xDEAD_BEEF).u64(1 << 40).str("铁锭");
    let bytes = w.finish();
    let mut r = Reader::new(&bytes);
    assert_eq!(r.u8(), Ok(7));
    assert_eq!(r.u32(), Ok(0xDEAD_BEEF));
    assert_eq!(r.u64(), Ok(1 << 40));
    assert_eq!(r.str().as_deref(), Ok("铁锭"));
    assert_eq!(r.remaining(), 0);
    assert_eq!(r.u8(), Err(PayloadError::Truncated));
    // 长度字段谎报时不越界。
    let mut lie = Writer::new();
    lie.u32(u32::MAX);
    assert_eq!(
        Reader::new(&lie.finish()).str(),
        Err(PayloadError::Truncated)
    );
}
