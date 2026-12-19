//! 验证线框版本协商、全部帧类型往返、物品名称表增量更新与跨顺序重映射。

use mw_wire::*;
use mw_world::{BlockId, Chunk, ChunkPos, LocalPos, AIR};

#[test]
fn version_negotiation_and_rejection() {
    assert_eq!(negotiate(&[1], &[1]), Some(1));
    assert_eq!(negotiate(&[1, 2, 4], &[4, 3, 1]), Some(4));
    assert_eq!(negotiate(&[1, 2], &[3, 4]), None);

    for bad_ver in [0u16, 2, 99, u16::MAX] {
        let frame = try_seal(bad_ver, Kind::Request, &[1, 2, 3]).unwrap();
        assert_eq!(open(&frame), Err(WireError::BadVersion(bad_ver)));
    }
    let mut bad_kind = try_seal(WIRE_VERSION, Kind::Request, &[]).unwrap();
    bad_kind[4] = 250;
    let body_len = bad_kind.len() - 4;
    let sum = crc32(&bad_kind[..body_len]).to_le_bytes();
    bad_kind[body_len..].copy_from_slice(&sum);
    assert_eq!(open(&bad_kind), Err(WireError::BadKind(250)));
}

#[test]
fn item_table_frame_roundtrip_and_guards() {
    let update = ItemTableUpdate {
        base_len: 0,
        names: vec!["base:copper".into(), "base:iron".into()],
    };
    let frame = seal_item_table(WIRE_VERSION, &update).unwrap();
    let (ver, decoded) = open_item_table(&frame).unwrap();
    assert_eq!(ver, WIRE_VERSION);
    assert_eq!(decoded, update);

    let wrong_kind = try_seal(WIRE_VERSION, Kind::Table, &[]).unwrap();
    assert_eq!(open_item_table(&wrong_kind), Err(WireError::BadKind(2)));

    let mut table = ItemTable::new();
    table.apply(&decoded).unwrap();
    assert_eq!(table.len(), 2);
    assert_eq!(table.name(0), Some("base:copper"));
    assert_eq!(table.slot("base:iron"), Some(1));

    // 只追加语义：基址不匹配、重复项、空名称均被拒绝且表状态保持不变。
    assert_eq!(
        table.apply(&ItemTableUpdate {
            base_len: 5,
            names: vec!["base:wood".into()],
        }),
        Err(WireError::TableGap { have: 2, base: 5 })
    );
    assert_eq!(
        table.apply(&ItemTableUpdate {
            base_len: 2,
            names: vec!["base:iron".into()],
        }),
        Err(WireError::BadPalette)
    );
    assert_eq!(
        table.apply(&ItemTableUpdate {
            base_len: 2,
            names: vec!["".into()],
        }),
        Err(WireError::BadPalette)
    );
    assert_eq!(table.len(), 2);

    table
        .apply(&ItemTableUpdate {
            base_len: 2,
            names: vec!["base:wood".into(), "base:coal".into()],
        })
        .unwrap();
    assert_eq!(
        table.slice_from(2).unwrap(),
        ItemTableUpdate {
            base_len: 2,
            names: vec!["base:wood".into(), "base:coal".into()],
        }
    );
    assert!(table.slice_from(5).is_err());

    let empty_name = encode_item_table(&ItemTableUpdate {
        base_len: 0,
        names: vec!["".into()],
    });
    assert_eq!(decode_item_table(&empty_name), Err(WireError::BadPalette));
    let mut trailing = encode_item_table(&update);
    trailing.push(0);
    assert_eq!(decode_item_table(&trailing), Err(WireError::BadRun));
}

#[test]
fn different_item_registration_order_maps_to_same_item() {
    let server_order = vec![
        "base:copper".to_owned(),
        "base:iron".to_owned(),
        "base:wood".to_owned(),
    ];
    let client_order = vec![
        "base:wood".to_owned(),
        "base:stone".to_owned(),
        "base:iron".to_owned(),
        "base:copper".to_owned(),
    ];
    let server_table = ItemTable::from_names(server_order.clone()).unwrap();
    let mut client_table = ItemTable::new();
    let first = seal_item_table(WIRE_VERSION, &server_table.slice_from(0).unwrap()).unwrap();
    let (_, decoded) = open_item_table(&first).unwrap();
    client_table.apply(&decoded).unwrap();
    let remap = client_table.remap_to(&client_order);
    assert!(remap.is_complete());

    for (remote_slot, stable_name) in server_order.iter().enumerate() {
        let payload = encode_drop_payload(DropPayload {
            item_slot: remote_slot as u32,
            count: 12,
        });
        let drop = decode_drop_payload(&payload, client_table.len()).unwrap();
        assert_eq!(drop.count, 12);
        let local_slot = remap.apply(drop.item_slot).expect("must map known item");
        assert_eq!(client_order[local_slot as usize], *stable_name);
    }

    // 服务端追加本机未知物品时，重映射返回 None 且绝不回退到 0 号槽。
    client_table
        .apply(&ItemTableUpdate {
            base_len: 3,
            names: vec!["base:uranium".into()],
        })
        .unwrap();
    let partial = client_table.remap_to(&client_order);
    assert!(!partial.is_complete());
    assert_eq!(partial.missing(), ["base:uranium"]);
    assert_eq!(partial.apply(3), None);

    // 越界槽位、零数量、截断字节均被拒绝。
    let bad_slot = encode_drop_payload(DropPayload {
        item_slot: 4,
        count: 1,
    });
    assert_eq!(
        decode_drop_payload(&bad_slot, client_table.len()),
        Err(WireError::BadPalette)
    );
    let zero_count = encode_drop_payload(DropPayload {
        item_slot: 0,
        count: 0,
    });
    assert_eq!(
        decode_drop_payload(&zero_count, client_table.len()),
        Err(WireError::BadRun)
    );
    assert_eq!(
        decode_drop_payload(&[1, 2, 3], 4),
        Err(WireError::Truncated)
    );
}

#[test]
fn session_table_slice_and_chunk_roundtrip() {
    let mut blocks = SessionTable::new();
    blocks
        .apply(&TableUpdate {
            base_len: 0,
            names: vec!["base:air".into(), "base:stone".into()],
        })
        .unwrap();
    assert_eq!(blocks.names(), ["base:air", "base:stone"]);
    assert_eq!(
        blocks.slice_from(1).unwrap(),
        TableUpdate {
            base_len: 1,
            names: vec!["base:stone".into()],
        }
    );
    assert_eq!(
        blocks.slice_from(3),
        Err(WireError::TableGap { have: 2, base: 3 })
    );

    let mut chunk = Chunk::filled(AIR);
    chunk.set(LocalPos::from_index(4), BlockId(1));
    let frame = try_seal(
        WIRE_VERSION,
        Kind::ChunkFull,
        &encode_full(ChunkPos::new(1, 0, -2), 5, &chunk, &|b| b.0),
    )
    .unwrap();
    let (ver, kind, body) = open(&frame).unwrap();
    assert_eq!((ver, kind), (WIRE_VERSION, Kind::ChunkFull));
    let mut reg = mw_world::Registry::new();
    reg.register(mw_world::BlockDef::solid("base:stone", 1))
        .unwrap();
    let remap = blocks.remap_to(&reg);
    let full = decode_full(body, blocks.len(), &remap).unwrap();
    assert_eq!(full.rev, 5);
    assert_eq!(full.chunk.get(LocalPos::from_index(4)), BlockId(1));
}
