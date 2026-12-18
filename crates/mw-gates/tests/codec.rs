use mw_gates::*;

fn exercise(b: &[u8]) {
    let _ = AddressBook::decode(b);
    let _ = Link::decode(b);
    let _ = Ends::decode(b);
    let _ = Cabin::decode(b);
    let _ = Quota::decode(b);
    let _ = Plot::decode(b);
    let _ = TrialState::decode(b);
}

#[test]
fn arbitrary_bytes_and_truncated_states() {
    let mut state = 3u64;
    for len in 0..512 {
        let mut b = vec![1];
        for _ in 0..len {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            b.push((state >> 32) as u8);
        }
        exercise(&b);
        exercise(&b[1..]);
        b[1..].fill(255);
        exercise(&b);
    }
    macro_rules! check {
        ($value:expr,$ty:ty) => {{
            let value = $value;
            let mut bytes = value.encode();
            assert_eq!(bytes[0], 1);
            assert_eq!(<$ty>::decode(&bytes).unwrap(), value);
            for i in 0..bytes.len() {
                assert!(<$ty>::decode(&bytes[..i]).is_err());
                bytes[i] ^= 255;
                exercise(&bytes);
                bytes[i] ^= 255;
            }
            bytes.push(0);
            assert!(<$ty>::decode(&bytes).is_err());
        }};
    }
    let mut book = AddressBook::default();
    book.add(Address(123), "基地").unwrap();
    let mut energy = 3000;
    let link = dial(&Rules::default(), &mut energy, &book, Address(123), 0, 200).unwrap();
    check!(link, Link);
    check!(book, AddressBook);
    check!(Ends::default(), Ends);
    check!(Cabin::new(250), Cabin);
    check!(Quota::full(), Quota);
    let mut plot = Plot::default();
    plot.enter(&mut vec![Stack {
        item: "铜".into(),
        count: 4,
        origin: Origin::Real,
    }]);
    check!(plot, Plot);
    let mut trial = TrialState::default();
    trial.deliver(&Trial::for_zone(1).unwrap(), 0, 60);
    check!(trial, TrialState);
}
