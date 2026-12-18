use super::*;

const KEY: Key = [-3, 5, 1];

fn answer(local: Option<&Snapshot>, value: Publication) -> Vec<u8> {
    let source: Source = Arc::new(move |_| Some(value.clone()));
    let request = request(KEY, local).unwrap();
    let reply = response(&source, &request[4..]).unwrap();
    assert_eq!(
        u32::from_le_bytes(reply[..4].try_into().unwrap()) as usize,
        reply.len() - 4
    );
    reply[4..].to_vec()
}

#[test]
fn rejects_invalid_or_stale_frames_without_modifying_the_base() -> Result<()> {
    let original = Snapshot::new(KEY, 8, vec![6; 1024])?;
    let next = Snapshot::new(KEY, 9, vec![6; 1025])?;
    let mut value = Publication::new(original.clone());
    assert!(value.advance(original.clone()).is_err());
    assert!(value.advance(Snapshot::new([0; 3], 9, vec![])?).is_err());
    value.advance(next.clone())?;
    let frame = answer(Some(&original), value);
    assert_eq!(frame[1], 2);
    assert!(frame.len() < 128);
    let decode_local = |b: &[u8]| decode(b, KEY, Some(&original));
    for n in 0..frame.len() {
        assert!(decode_local(&frame[..n]).is_err());
    }
    for n in 0..frame.len() {
        let mut bad = frame.clone();
        bad[n] ^= 0x20;
        assert!(decode_local(&bad).is_err(), "mutation at {n}");
    }
    let mut too_large = frame.clone();
    too_large[HEADER + 32..HEADER + 36].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(decode_local(&too_large).is_err());
    assert!(decode(&frame, KEY, None).is_err());
    assert!(decode(&frame, KEY, Some(&next)).is_err());
    let old = answer(None, Publication::new(original.clone()));
    assert!(decode(&old, KEY, Some(&next)).is_err());
    assert!(decode(&frame, [1; 3], Some(&original)).is_err());
    assert_eq!(original.bytes(), &[6; 1024]);
    assert_eq!(decode_local(&frame)?, (Transfer::Delta, next));
    Ok(())
}

#[test]
fn changing_lengths_and_sparse_edits_round_trip() -> Result<()> {
    let mut seed = 1103u64;
    let mut random = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (seed >> 32) as usize
    };
    let mut local = Snapshot::new(KEY, 0, Vec::new())?;
    let mut value = Publication::new(local.clone());
    for revision in 1..=300 {
        let mut bytes = local.bytes().to_vec();
        bytes.resize(random() % 9000, 0);
        for _ in 0..(random() % 128) {
            if !bytes.is_empty() {
                let index = random() % bytes.len();
                bytes[index] = random() as u8;
            }
        }
        let next = Snapshot::new(KEY, revision, bytes)?;
        value.advance(next.clone())?;
        let reply = answer(Some(&local), value.clone());
        assert!(reply.len() <= HEADER + next.bytes().len());
        let (_, decoded) = decode(&reply, KEY, Some(&local))?;
        assert_eq!(decoded, next);
        local = decoded;
    }
    assert!(Snapshot::new(KEY, 0, vec![0; MAX_BYTES + 1]).is_err());
    Ok(())
}
