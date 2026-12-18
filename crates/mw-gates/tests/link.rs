use mw_gates::*;

fn setup(free: u64) -> (Link, u64, Ends) {
    let mut book = AddressBook::default();
    book.add(Address(1), "接收站").unwrap();
    let mut energy = 5000;
    let link = dial(&Rules::default(), &mut energy, &book, Address(1), 2, 0).unwrap();
    (
        link,
        energy,
        Ends {
            sender_stock: 3000,
            receiver_free: free,
            ..Default::default()
        },
    )
}

#[test]
fn dial_and_exact_close() {
    let rules = Rules::default();
    let (mut link, mut energy, mut ends) = setup(5000);
    assert_eq!(energy, 1000);
    assert_eq!(link.phase(), LinkPhase::Dialing);
    let mut book = AddressBook::default();
    assert_eq!(
        link.redial(&rules, &mut energy, &book, Address(1), 2, 100),
        Err(DialError::Busy)
    );
    assert_eq!(energy, 1000);
    link.advance_to(&rules, &mut energy, &mut ends, 4999);
    assert_eq!(ends.in_transit, 0);
    link.advance_to(&rules, &mut energy, &mut ends, 5000);
    assert!(link.allows_people());
    assert_eq!(
        (link.phase(), energy, ends.in_transit),
        (LinkPhase::Open, 990, 20)
    );
    link.advance_to(&rules, &mut energy, &mut ends, 104999);
    assert_eq!((link.delivered(), energy, ends.in_transit), (1980, 0, 20));
    link.advance_to(&rules, &mut energy, &mut ends, 105000);
    assert_eq!(
        (link.phase(), link.reserved_seconds()),
        (LinkPhase::Closed, 100)
    );
    assert_eq!(
        (
            ends.receiver_stock,
            ends.sender_stock,
            ends.in_transit,
            energy
        ),
        (2000, 1000, 0, 0)
    );
    let mut low = 3999;
    assert_eq!(
        dial(&rules, &mut low, &book, Address(1), 2, 0),
        Err(DialError::UnknownAddress)
    );
    book.add(Address(1), "接收站").unwrap();
    assert_eq!(
        dial(&rules, &mut low, &book, Address(1), 2, 0),
        Err(DialError::NotEnoughEnergy {
            need: 4000,
            have: 3999
        })
    );
    assert_eq!(low, 3999);
    link.redial(&rules, &mut low, &book, Address(1), 0, 108000)
        .unwrap();
    assert_eq!(low, 1999);
    assert_eq!(
        dial(&rules, &mut low, &book, Address(1), 0, u64::MAX),
        Err(DialError::Overflow)
    );
    assert_eq!(low, 1999);
}

fn drive(stock: u64, free: u64, step: u64, save_at: u64, end: u64) -> (Link, u64, Ends) {
    let (mut link, mut energy, mut ends) = setup(free);
    ends.sender_stock = stock;
    let mut time = 0;
    while time < end {
        let next = time.saturating_add(step).min(end);
        time = if time < save_at {
            next.min(save_at)
        } else {
            next
        };
        link.try_advance_to(&Rules::default(), &mut energy, &mut ends, time)
            .unwrap();
        if time == save_at {
            link = Link::decode(&link.encode()).unwrap();
            ends = Ends::decode(&ends.encode()).unwrap();
        }
        assert_eq!(
            ends.sender_stock + ends.in_transit + ends.receiver_stock,
            stock
        );
        assert_eq!(energy, 1000 - link.reserved_seconds() * 10);
        assert_eq!(ends.receiver_stock, link.delivered());
        assert_eq!(ends.receiver_free + ends.receiver_stock, free);
    }
    (link, energy, ends)
}

#[test]
fn save_and_arbitrary_steps() {
    let expected = drive(3000, 3000, 1, 50000, 105000);
    for step in [1000, 7000, u64::MAX] {
        assert_eq!(drive(3000, 3000, step, 50000, 105000), expected);
    }
    for i in 1..=64 {
        let stock = i * 73 % 3017;
        let free = i * 37 % 2001;
        let end = i * 1793;
        let save_at = (i * 7811) % end;
        let reference = drive(stock, free, 1, end + 1, end);
        for step in [i * 413, 1000, end] {
            assert_eq!(drive(stock, free, step, save_at, end), reference);
        }
    }
}

#[test]
fn rejection_rolls_back_without_splitting() {
    let (link, energy, ends) = drive(3000, 20, 1, 12000, 110000);
    assert_eq!(
        (
            link.phase(),
            energy,
            ends.receiver_stock,
            ends.sender_stock,
            ends.in_transit
        ),
        (LinkPhase::Closed, 0, 20, 2980, 0)
    );
    assert_eq!(drive(35, 34, 105000, 50000, 105000).2.receiver_stock, 20);
    assert_eq!(drive(35, 35, 105000, 50000, 105000).2.receiver_stock, 35);
    let (mut link, mut energy, mut ends) = setup(3000);
    let r = Rules::default();
    link.set_accept(Accept {
        cargo: false,
        people: true,
    });
    link.advance_to(&r, &mut energy, &mut ends, 30000);
    assert_eq!((ends.receiver_stock, ends.in_transit), (0, 20));
    assert!(link.allows_people());
    link.set_accept(Accept {
        cargo: true,
        people: false,
    });
    assert!(!link.allows_people());
    link.advance_to(&r, &mut energy, &mut ends, 31000);
    link.close(&mut ends).unwrap();
    assert_eq!(
        (ends.receiver_stock, ends.sender_stock, ends.in_transit),
        (20, 2980, 0)
    );
    assert_eq!(Link::decode(&link.encode()).unwrap(), link);
}

#[test]
fn long_jump_and_invalid_ledger() {
    let (mut link, mut energy, mut ends) = setup(2999);
    let rules = Rules {
        upkeep: 0,
        ..Default::default()
    };
    link.advance_to(&rules, &mut energy, &mut ends, u64::MAX);
    assert_eq!(
        (link.delivered(), ends.in_transit, energy),
        (2980, 20, 1000)
    );
    assert_eq!(Link::decode(&link.encode()).unwrap(), link);
    let old = link.clone();
    ends.in_transit = 0;
    assert!(link
        .try_advance_to(&rules, &mut energy, &mut ends, u64::MAX)
        .is_err());
    assert_eq!(link, old);
    assert!(link
        .try_advance_to(&rules, &mut energy, &mut ends, 0)
        .is_err());
}
