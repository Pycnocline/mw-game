//! 掉落物扩展线载荷编解码回归测试（含与联机位姿共享的示例向量与旧版 8 字节兼容）。

use mw_wire::{
    decode_drop_any, decode_drop_meta, encode_drop_meta, encode_drop_payload, remap_drop_payload,
    DecodedDrop, DropMeta, DropPayload, WireError, DROP_DEFAULT_DIM, DROP_DEFAULT_FRAME,
};

#[test]
fn drop_meta_round_trips_shared_vector_and_rejects_corruption() {
    let meta = DropMeta {
        item_slot: 2,
        count: 3,
        dim: DROP_DEFAULT_DIM.to_owned(),
        space_id: Some(7),
        frame: "space:7".to_owned(),
        local_pos_mm: [1250, 2500, -3750],
        time_ms: 1250,
        version: 3,
    };
    let bytes = encode_drop_meta(&meta).unwrap();
    assert!(bytes.len() > 8);
    assert_eq!(decode_drop_meta(&bytes, 4).unwrap(), meta);
    assert_eq!(
        decode_drop_any(&bytes, 4).unwrap(),
        DecodedDrop::Meta(meta.clone())
    );
    assert_eq!(decode_drop_meta(&bytes, 2), Err(WireError::BadPalette));

    for cut in 0..bytes.len() {
        assert!(decode_drop_meta(&bytes[..cut], 4).is_err(), "cut {cut}");
    }
    let mut trailing = bytes.clone();
    trailing.push(0);
    assert!(decode_drop_meta(&trailing, 4).is_err());

    let remapped = remap_drop_payload(&bytes, 4, |slot| (slot == 2).then_some(1)).unwrap();
    let decoded = decode_drop_meta(&remapped, 4).unwrap();
    assert_eq!(decoded.item_slot, 1);
    assert_eq!(decoded.dim, DROP_DEFAULT_DIM);
    assert_eq!(decoded.space_id, Some(7));
    assert_eq!(decoded.frame, "space:7");
    assert_eq!(decoded.local_pos_mm, [1250, 2500, -3750]);
    assert_eq!(decoded.time_ms, 1250);
    assert_eq!(decoded.version, 3);
}

#[test]
fn drop_meta_overworld_and_legacy_v1_coexist() {
    let legacy = encode_drop_payload(DropPayload {
        item_slot: 1,
        count: 5,
    });
    assert_eq!(
        decode_drop_any(&legacy, 4).unwrap(),
        DecodedDrop::Legacy(DropPayload {
            item_slot: 1,
            count: 5,
        })
    );
    let overworld = DropMeta {
        item_slot: 0,
        count: 1,
        dim: DROP_DEFAULT_DIM.to_owned(),
        space_id: None,
        frame: DROP_DEFAULT_FRAME.to_owned(),
        local_pos_mm: [0, 12_000, 0],
        time_ms: 500,
        version: 1,
    };
    let encoded = encode_drop_meta(&overworld).unwrap();
    assert_eq!(decode_drop_meta(&encoded, 1).unwrap(), overworld);
    assert!(encode_drop_meta(&DropMeta {
        count: 0,
        ..overworld.clone()
    })
    .is_err());
    assert!(encode_drop_meta(&DropMeta {
        dim: String::new(),
        ..overworld.clone()
    })
    .is_err());
    assert!(encode_drop_meta(&DropMeta {
        frame: String::new(),
        ..overworld
    })
    .is_err());
}
