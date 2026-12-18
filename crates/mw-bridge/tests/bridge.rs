use mw_bridge::*;

const KINDS: [EventKind; 9] = [
    EventKind::PowerLost,
    EventKind::PowerBack,
    EventKind::StoreFull,
    EventKind::Starved,
    EventKind::OrderDone,
    EventKind::OrderLate,
    EventKind::RequestPosted,
    EventKind::RequestClosed,
    EventKind::Chat,
];

fn event(kind: EventKind) -> BridgeEvent {
    BridgeEvent {
        kind,
        at_ms: 21_900_000,
        base_name: "北矿场".into(),
        amount: 3,
        author: Some("小明".into()),
        text: Some("明天上线补货".into()),
    }
}
#[test]
fn templates_and_offsets() {
    let bodies = [
        "停电",
        "供电恢复",
        "存储已满",
        "3 台机器缺料停机",
        "订单完成 ×3",
        "订单将延迟",
        "新需求 ×3",
        "需求已关闭",
    ];
    for (kind, text) in KINDS.into_iter().zip(bodies) {
        assert_eq!(
            format_event(&event(kind), 480),
            format!("[自动转发] 北矿场：{text}（14:05）")
        );
        assert_eq!(
            format_event(&event(kind), -300),
            format!("[自动转发] 北矿场：{text}（01:05）")
        );
    }
    let mut e = event(EventKind::PowerLost);
    e.at_ms = 0;
    assert_eq!(format_event(&e, -1), "[自动转发] 北矿场：停电（23:59）");
}

#[test]
fn public_chat_byte_limit() {
    let mut chat = event(EventKind::Chat);
    assert_eq!(format_event(&chat, 0), "[自动转发] 小明：明天上线补货");
    chat.text = Some("字".repeat(83) + "A");
    assert_eq!(
        format_event(&chat, 0),
        format!("[自动转发] 小明：{}", "字".repeat(66))
    );
    chat.text = Some("A".repeat(200) + "字");
    assert_eq!(
        format_event(&chat, 0),
        format!("[自动转发] 小明：{}", "A".repeat(200))
    );
}

fn burst(n: usize) -> Outbox {
    let mut o = Outbox::new();
    for _ in 0..n {
        o.push(event(EventKind::PowerLost));
    }
    o
}
#[test]
fn bucket_limits_and_refill() {
    let mut o = burst(25);
    assert_eq!(o.poll(0, 0).len(), 20);
    assert!(o.poll(2999, 0).is_empty());
    assert_eq!(o.poll(3000, 0), ["[自动转发] 另有 5 条事件已合并"]);
    assert!(o.poll(60000, 0).is_empty());
    // 空桶整整补充一分钟后达到上限。汇总也会消耗一枚令牌。
    for t in [60_000, 120_000, u64::MAX] {
        let mut empty = burst(20);
        assert_eq!(empty.poll(0, 0).len(), 20);
        for _ in 0..25 {
            empty.push(event(EventKind::PowerBack));
        }
        assert_eq!(empty.poll(t, 0).len(), 20);
    }
}

#[test]
fn summary_precedes_new_events() {
    let mut o = burst(25);
    assert_eq!(o.poll(0, 0).len(), 20);
    o.push(event(EventKind::PowerBack));
    assert_eq!(o.poll(3000, 0), ["[自动转发] 另有 6 条事件已合并"]);
    o.push(event(EventKind::OrderDone));
    assert!(o.poll(5999, 0).is_empty());
    assert_eq!(o.poll(6000, 0), ["[自动转发] 另有 1 条事件已合并"]);
}
#[test]
fn bounded_queue_save_and_corruption() {
    let mut o = burst(100_000);
    let bytes = o.encode();
    assert!(bytes.len() < 10_000);
    let mut saved = Outbox::decode(&bytes).unwrap();
    for time in [1000, 2999, 4000, 60000] {
        assert_eq!(saved.poll(time, 0), o.poll(time, 0));
        saved = Outbox::decode(&saved.encode()).unwrap();
        assert_eq!(o, saved);
    }
    for n in 0..bytes.len() {
        assert!(Outbox::decode(&bytes[..n]).is_err());
    }
    let mut bad = bytes;
    bad[4] ^= 1;
    assert_eq!(Outbox::decode(&bad), Err(DecodeError::Corrupt));
}
#[test]
fn retry_schedule() {
    assert_eq!(Backoff::MAX_ATTEMPTS, 5);
    assert_eq!(
        (1..=5)
            .map(|n| Backoff::delay_ms(n).unwrap())
            .collect::<Vec<_>>(),
        [3000, 6000, 12000, 24000, 48000]
    );
    for n in [0, 6, u32::MAX] {
        assert_eq!(Backoff::delay_ms(n), None);
    }
}
#[test]
fn only_read_queries() {
    for text in ["!基地 北矿场", "!基地  北矿场", "!基地\t北矿场"] {
        assert_eq!(
            parse_inbound(text),
            Parsed::Query(Query::BaseStatus {
                base: "北矿场".into()
            })
        );
    }
    assert_eq!(
        parse_inbound("!库存 钢板 北矿场"),
        Parsed::Query(Query::Stock {
            item: "钢板".into(),
            base: "北矿场".into()
        })
    );
    for write in ["!下单 齿轮 10", "!关机", "!开机", "!设置名称"] {
        assert_eq!(parse_inbound(write), Parsed::WriteRefused);
    }
    for other in [
        "!库存 钢板",
        "!基地",
        "!删除 1",
        "!基地 北矿场 多余",
        "!基地\n北矿场",
        "!库存 钢板 北矿场 多余",
    ] {
        assert_eq!(parse_inbound(other), Parsed::Malformed);
    }
    assert_eq!(parse_inbound("你好"), Parsed::NotCommand);
    assert_eq!(
        parse_inbound(&("!基地 ".to_owned() + &"字".repeat(65))),
        Parsed::Malformed
    );
}
#[test]
fn every_event_has_visible_origin() {
    for kind in KINDS {
        for text in ["", "测试", "北矿场\r\n其他玩家：", "\u{202e}消息", "😀"] {
            for offset in [i32::MIN, -1441, 0, 1440, i32::MAX] {
                let e = BridgeEvent {
                    author: Some(text.into()),
                    base_name: text.into(),
                    text: Some(text.into()),
                    at_ms: u64::MAX,
                    amount: u64::MAX,
                    ..event(kind)
                };
                let msg = format_event(&e, offset);
                assert!(msg.starts_with("[自动转发] "));
                assert_eq!(msg.lines().count(), 1);
            }
        }
    }
}
