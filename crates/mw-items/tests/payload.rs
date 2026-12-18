use mw_items::save::{from_json, to_json};
use mw_items::{builtin, Inventory, ItemRegistry, ItemStack};
use mw_payload::{
    export_payload, import_payload, BlockEntityPayload, ItemKeys, Payload, PayloadError, Reader,
    Writer, MAX_BYTES,
};

/// 测试用的“箱子”：一排物品，编码为 数量 + 每项 键名 与 件数。
#[derive(Default, Debug, PartialEq)]
struct TestChest(Vec<(u32, u32)>);

impl BlockEntityPayload for TestChest {
    fn domain(&self) -> &'static str {
        "chest"
    }
    fn version(&self) -> u8 {
        2
    }
    fn export(&self, keys: &dyn ItemKeys) -> Option<Vec<u8>> {
        let rows: Vec<_> = self
            .0
            .iter()
            .filter_map(|&(i, n)| Some((keys.key_of(i)?, n)))
            .collect();
        if rows.is_empty() {
            return None;
        }
        let mut w = Writer::new();
        w.u32(rows.len() as u32);
        for (k, n) in rows {
            w.str(&k).u32(n);
        }
        Some(w.finish())
    }
    fn import(
        &mut self,
        version: u8,
        bytes: &[u8],
        keys: &dyn ItemKeys,
    ) -> Result<(), PayloadError> {
        assert!(version <= 2);
        let mut r = Reader::new(bytes);
        let n = r.u32()?;
        let mut rows = Vec::new();
        for _ in 0..n {
            let (key, count) = (r.str()?, r.u32()?);
            // 认不出的物品跳过这一项，不让整份失败。
            if let Some(id) = keys.id_of(&key) {
                rows.push((id, count));
            }
        }
        self.0 = rows;
        Ok(())
    }
}

fn chest_item(reg: &ItemRegistry) -> ItemStack {
    ItemStack::new(reg.id("chest").or(reg.id("stone")).unwrap(), 1)
}

#[test]
fn a_chest_round_trips_through_an_item_stack_and_a_save() {
    let (reg, _) = builtin().unwrap();
    let (dirt, iron) = (reg.id("dirt").unwrap().0, reg.id("iron_ingot").unwrap().0);
    let chest = TestChest(vec![(dirt, 64), (iron, 3)]);
    let payload = export_payload(&chest, &reg).unwrap().unwrap();
    assert_eq!((payload.domain.as_str(), payload.version), ("chest", 2));
    let stack = reg.with_payload(chest_item(&reg), &payload).unwrap();
    assert_eq!(reg.payload(stack, "chest"), Some(payload.clone()));
    // 存档往返后内容还在，句柄不同但内容相同的堆视为同种。
    let mut inv = Inventory::new(4);
    inv.set(0, Some(stack));
    let loaded = from_json(&reg, &to_json(&reg, &inv)).unwrap();
    let back = loaded.get(0).unwrap();
    assert!(back.same_kind(&stack));
    let mut restored = TestChest::default();
    import_payload(&mut restored, &reg.payload(back, "chest").unwrap(), &reg).unwrap();
    assert_eq!(restored, chest);
}

#[test]
fn stacks_with_different_contents_do_not_merge_but_empty_ones_do() {
    let (reg, _) = builtin().unwrap();
    let base = chest_item(&reg);
    let a = reg
        .with_payload(
            base,
            &Payload {
                domain: "chest".into(),
                version: 1,
                bytes: vec![1],
            },
        )
        .unwrap();
    let b = reg
        .with_payload(
            base,
            &Payload {
                domain: "chest".into(),
                version: 1,
                bytes: vec![2],
            },
        )
        .unwrap();
    let a2 = reg
        .with_payload(
            base,
            &Payload {
                domain: "chest".into(),
                version: 1,
                bytes: vec![1],
            },
        )
        .unwrap();
    assert!(!a.same_kind(&b));
    assert!(a.same_kind(&a2), "相同内容共用一份数据");
    assert!(reg.without_payload(a, "chest").same_kind(&base));
    // 空箱子不导出，物品保持普通堆。
    assert_eq!(export_payload(&TestChest::default(), &reg), Ok(None));
}

#[test]
fn domains_are_independent_and_bad_payloads_are_refused() {
    let (reg, _) = builtin().unwrap();
    let base = chest_item(&reg);
    let p = |d: &str, v| Payload {
        domain: d.into(),
        version: 1,
        bytes: vec![v],
    };
    let both = reg
        .with_payload(
            reg.with_payload(base, &p("chest", 1)).unwrap(),
            &p("tank", 9),
        )
        .unwrap();
    assert_eq!(reg.payload(both, "chest").unwrap().bytes, vec![1]);
    assert_eq!(reg.payload(both, "tank").unwrap().bytes, vec![9]);
    assert_eq!(reg.payload(both, "machine"), None);
    // 域名对不上、版本太新、数据被截断、过大，都明确报错。
    let mut chest = TestChest::default();
    assert!(matches!(
        import_payload(&mut chest, &p("tank", 1), &reg),
        Err(PayloadError::Invalid(_))
    ));
    let newer = Payload {
        domain: "chest".into(),
        version: 3,
        bytes: vec![],
    };
    assert_eq!(
        import_payload(&mut chest, &newer, &reg),
        Err(PayloadError::UnknownVersion(3))
    );
    let cut = Payload {
        domain: "chest".into(),
        version: 2,
        bytes: vec![1, 0, 0],
    };
    assert_eq!(
        import_payload(&mut chest, &cut, &reg),
        Err(PayloadError::Truncated)
    );
    let big = Payload {
        domain: "chest".into(),
        version: 1,
        bytes: vec![0; MAX_BYTES + 1],
    };
    assert_eq!(
        reg.with_payload(base, &big),
        Err(PayloadError::TooLarge(MAX_BYTES + 1))
    );
}

#[test]
fn unknown_items_are_skipped_instead_of_failing_the_import() {
    let (reg, _) = builtin().unwrap();
    let mut w = Writer::new();
    w.u32(2).str("no_such_item").u32(5).str("dirt").u32(7);
    let mut chest = TestChest::default();
    chest.import(2, &w.finish(), &reg).unwrap();
    assert_eq!(chest.0, vec![(reg.id("dirt").unwrap().0, 7)]);
}
