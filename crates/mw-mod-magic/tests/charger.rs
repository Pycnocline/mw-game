//! 充谐台：每秒按规则速率收一种基谐，取走要够数，存读不丢。

use mw_mod_magic::{ChargerView, CHARGER_CAP};
use mw_runtime::sites::supply_link::Needs;
use mw_runtime::sites::Site;

fn second(c: &mut ChargerView, offered: &str) -> u32 {
    c.advance(0, 1000, 0);
    let Some((kind, n)) = c.need() else { return 0 };
    if kind != offered {
        return 0;
    }
    let out = c.edit("fill", &[&kind, &n.to_string()]).unwrap();
    u32::from_le_bytes(out.try_into().unwrap())
}

#[test]
fn rotates_and_respects_the_rate() {
    let mut c = ChargerView::place(&[]).unwrap();
    // 邻居只有刚：四秒轮到一次，每次至多 10。
    let got: u32 = (0..40).map(|_| second(&mut c, "rigid")).sum();
    assert_eq!(got, CHARGER_CAP);
    assert_eq!(c.stock, [CHARGER_CAP, 0, 0, 0]);
    assert!(c.edit("take", &["0", "1", "0", "0"]).is_err());
    c.edit("take", &["30", "0", "0", "0"]).unwrap();
    assert_eq!(c.stock[0], CHARGER_CAP - 30);
    assert_eq!(ChargerView::decode(&c.encode()).unwrap(), c);
    assert!(c.edit("fill", &["tough", "5"]).is_err());
}
