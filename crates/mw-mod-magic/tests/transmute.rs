//! 缓转台站点。手算期望：
//! 从 0 推进到 25000 毫秒跨过 2 个周期，欠 2 个、排 1 条读请求（编号 0），下个周期还差 5000 毫秒。
//! 答复第 1 格（序号 1，偏移 (0,0,-1)）为 dirt、其余 stone：排写请求（编号 1）把它换成 grass，要求原为 dirt，欠 1。
//! 写成功后 converted=1，还欠 1，接着排读请求（编号 2）；全是 stone 时没得转，欠账清零、请求清空。
//! 一次推进 10000000 毫秒欠账封顶 64。

use mw_mod_magic::{SlowTransmuter, TRANSMUTE_ID};
use mw_runtime::sites::world_link::WorldRequest;
use mw_runtime::sites::Site;

fn names(dirt_at: Option<usize>) -> Vec<String> {
    (0..8)
        .map(|i| {
            if Some(i) == dirt_at {
                "base:dirt".into()
            } else {
                "base:stone".into()
            }
        })
        .collect()
}

fn reply(site: &mut SlowTransmuter, id: u32, around: &[String]) {
    let id = id.to_string();
    let mut args = vec![id.as_str()];
    args.extend(around.iter().map(String::as_str));
    site.edit("world", &args).unwrap();
}

#[test]
fn owed_periods_read_then_write_then_stop_when_nothing_matches() {
    assert_eq!(SlowTransmuter::ID, TRANSMUTE_ID);
    let mut s = SlowTransmuter::place(&[]).unwrap();
    assert!(s.advance(0, 25_000, 0));
    assert_eq!(s.view().owed, 2);
    assert_eq!(s.delay_ms(25_000).map(|d| d.get()), Some(5_000));
    assert!(matches!(
        s.view().requests[..],
        [WorldRequest::Read { id: 0, .. }]
    ));

    reply(&mut s, 0, &names(Some(1)));
    assert_eq!(
        s.view().requests,
        vec![WorldRequest::Write {
            id: 1,
            offset: [0, 0, -1],
            block: "base:grass".into(),
            expect: Some("base:dirt".into()),
        }]
    );
    let back = SlowTransmuter::decode(&s.encode()).unwrap();
    assert_eq!(back, s);

    s.edit("done", &["1", "1"]).unwrap();
    assert_eq!((s.view().converted, s.view().owed), (1, 1));
    reply(&mut s, 2, &names(None));
    assert_eq!((s.view().owed, s.view().requests.len()), (0, 0));
    assert_eq!(s.dismantle(None).unwrap(), b"converted=1");
}

#[test]
fn owed_periods_are_capped_and_bad_archives_are_refused() {
    let mut s = SlowTransmuter::place(&[]).unwrap();
    s.advance(0, 10_000_000, 0);
    assert_eq!(s.view().owed, 64);
    assert!(SlowTransmuter::decode(&[0; 4]).is_err());
    let mut bytes = s.encode();
    bytes.push(0);
    assert!(SlowTransmuter::decode(&bytes).is_err());
}
