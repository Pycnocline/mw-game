//! 个体物品载体：期望值按约定手写，不从实现反推。
use mw_genome::{Gene, Genome, Schema};
use mw_individual::{attach, is_individual, kind, read, strip, INDIVIDUAL_KEY};
use mw_items::{ItemRegistry, ItemStack};

fn schema(kind: &str) -> Schema {
    let json = format!(
        r#"{{"kind":"{kind}","loci":[
        {{"id":"species","alleles":[{{"id":"wild","dominant":true}},{{"id":"shade","dominant":false}}]}},
        {{"id":"work","alleles":[{{"id":"slow","dominant":false}},{{"id":"steady","dominant":true}}]}}]}}"#
    );
    Schema::from_json(&json).unwrap()
}

fn reg() -> ItemRegistry {
    ItemRegistry::from_json(
        r#"{"items":[{"key":"bee_drone","name":"drone","category":"material"}]}"#,
    )
    .unwrap()
}

fn genome(a: [(u16, u16); 2]) -> Genome {
    Genome {
        genes: a
            .iter()
            .map(|&(first, second)| Gene { first, second })
            .collect(),
        identified: 0,
    }
}

#[test]
fn round_trip_keeps_alleles_and_identification() {
    let (r, s) = (reg(), schema("bee"));
    let base = ItemStack::new(r.id("bee_drone").unwrap(), 1);
    let mut g = genome([(1, 0), (1, 1)]);
    g.identify(1);
    let st = attach(&r, base, &s, &g).unwrap();
    assert!(is_individual(&r, st) && !is_individual(&r, base));
    assert_eq!(kind(&r, st).as_deref(), Some("bee"));
    let back = read(&r, st, &s).unwrap().unwrap();
    // 位点 0 是（shade，wild）；位点 1 是（steady，steady）且已鉴定。
    assert_eq!(
        back.genes[0],
        Gene {
            first: 1,
            second: 0
        }
    );
    assert_eq!(
        back.genes[1],
        Gene {
            first: 1,
            second: 1
        }
    );
    assert!(!back.is_identified(0) && back.is_identified(1));
}

#[test]
fn equal_genomes_merge_and_different_do_not() {
    let (r, s) = (reg(), schema("bee"));
    let base = ItemStack::new(r.id("bee_drone").unwrap(), 1);
    let a = attach(&r, base, &s, &genome([(0, 0), (1, 1)])).unwrap();
    let b = attach(&r, base, &s, &genome([(0, 0), (1, 1)])).unwrap();
    let c = attach(&r, base, &s, &genome([(0, 1), (1, 1)])).unwrap();
    assert!(a.same_kind(&b));
    assert!(!a.same_kind(&c));
}

#[test]
fn strip_and_plain_items_and_errors() {
    let (r, s) = (reg(), schema("bee"));
    let base = ItemStack::new(r.id("bee_drone").unwrap(), 1);
    assert_eq!(read(&r, base, &s).unwrap(), None);
    let st = attach(&r, base, &s, &genome([(0, 0), (0, 0)])).unwrap();
    assert_eq!(strip(&r, st), base);
    // 种类不符不能读成别的物种。
    assert!(read(&r, st, &schema("crop")).is_err());
    // 等位编号越界，拒绝写入。
    assert!(attach(&r, base, &s, &genome([(5, 0), (0, 0)])).is_err());
    // 损坏的数据读出错误，种类查询给不出结果。
    let bad = r.with_entry(base, INDIVIDUAL_KEY, Some(vec![1, 255]));
    assert!(read(&r, bad, &s).is_err());
    assert_eq!(kind(&r, bad), None);
}
