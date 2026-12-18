use mw_genome::*;
use serde_json::json;

fn schema() -> Schema {
    Schema::from_json(include_str!("fixtures/bee_schema.json")).unwrap()
}

fn named_loci(names: &[&str]) -> Schema {
    let loci = names
        .iter()
        .map(|id| json!({"id":id,"alleles":[{"id":"normal","dominant":true}]}))
        .collect::<Vec<_>>();
    Schema::from_json(&json!({"kind":"bee","loci":loci}).to_string()).unwrap()
}

#[test]
fn schema_limits_duplicate_names_and_explicit_indices() {
    let mut source: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/bee_schema.json")).unwrap();
    let parse = |v: &serde_json::Value| Schema::from_json(&v.to_string());
    source["loci"][2]["alleles"][1]["index"] = json!(0);
    let err = parse(&source).unwrap_err();
    assert!(err.contains("temp_tol") && err.contains("t1"));
    source["loci"][2]["alleles"][1]["index"] = json!(1);
    assert!(parse(&source).is_ok());
    source["loci"][1]["id"] = json!("species");
    assert!(parse(&source).unwrap_err().contains("species"));
    source["loci"][1]["id"] = json!("work");
    source["loci"][0]["alleles"][1]["id"] = json!("wild");
    assert!(parse(&source).unwrap_err().contains("wild"));
    source["loci"][0]["alleles"] = json!([]);
    assert!(parse(&source).unwrap_err().contains("species"));
    let mut alleles = (0..=256)
        .map(|i| json!({"id":format!("a{i}"),"dominant":true}))
        .collect::<Vec<_>>();
    source["loci"][0]["alleles"] = json!(alleles);
    assert!(parse(&source).unwrap_err().contains("a256"));
    alleles.pop();
    source["loci"][0]["alleles"] = json!(alleles);
    assert_eq!(parse(&source).unwrap().allele(0, "a255"), Some(255));
}

#[test]
fn maximum_identification_mask_works() {
    let mut source = json!({"kind":"bee","loci":[]});
    for i in 0..33 {
        source["loci"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":i.to_string(),"alleles":[{"id":"a","dominant":true}]}));
    }
    assert!(Schema::from_json(&source.to_string()).is_err());
    source["loci"].as_array_mut().unwrap().pop();
    let s = Schema::from_json(&source.to_string()).unwrap();
    let mut bank = GeneBank::new();
    for i in 0..32 {
        assert!(bank.register(&s, i, 0));
    }
    let t = build_template(&s, &bank, &[Some(0); 32]).unwrap();
    let g = template_genome(&s, &t);
    assert_eq!(g.identified, u32::MAX);
    assert!(g.is_identified(31));
    assert!(!g.is_identified(32));
}

#[test]
fn template_requires_every_pick_in_the_right_kind() {
    let s = named_loci(&[
        "species",
        "work",
        "life",
        "fertility",
        "temp_tol",
        "humid_tol",
    ]);
    let mut other = s.clone();
    other.kind = "tree".into();
    let mut bank = GeneBank::new();
    assert!(bank.register(&other, 5, 0));
    for i in 0..5 {
        assert!(bank.register(&s, i, 0));
        assert!(!bank.register(&s, i, 0));
    }
    assert_eq!(bank.progress(&s), (5, 6));
    let picks = [Some(0); 6];
    assert_eq!(
        build_template(&s, &bank, &picks[..5]),
        Err(vec![Gap::NotPicked("humid_tol".into())])
    );
    assert_eq!(
        build_template(&s, &bank, &picks),
        Err(vec![Gap::NotRegistered("humid_tol".into())])
    );
    assert!(bank.register(&s, 5, 0));
    let t = build_template(&s, &bank, &picks).unwrap();
    let g = template_genome(&s, &t);
    assert_eq!(g.identified, 63);
    assert!(g.genes.iter().all(Gene::is_pure));
    assert_eq!(bank.progress(&s), (6, 6));
    let bytes = bank.encode();
    assert_eq!(GeneBank::decode(&bytes).unwrap().encode(), bytes);
    let (clean, removed) = GeneBank::decode_for(&bytes, &[s.clone(), other]).unwrap();
    assert_eq!((clean, removed), (bank, 0));
    let (clean, removed) = GeneBank::decode_for(&bytes, &[s]).unwrap();
    assert_eq!(removed, 1);
    assert_ne!(clean.encode(), bytes);
    let mut corrupt = bytes;
    corrupt[0] = 255;
    assert!(GeneBank::decode(&corrupt).is_err());
    assert!(GeneBank::decode(&[1, 255, 255, 255, 255]).is_err());
}

#[test]
fn stable_ids_survive_schema_reordering_and_retirement() {
    let old = schema();
    let mut bank = GeneBank::new();
    bank.register(&old, 0, 1);
    bank.register(&old, 0, 2);
    let mut new = old.clone();
    new.loci[0].alleles.pop();
    new.loci[0].alleles.swap(0, 1);
    new.loci.swap(0, 1);
    let (clean, removed) =
        GeneBank::decode_for(&bank.encode(), std::slice::from_ref(&new)).unwrap();
    assert_eq!(removed, 1);
    assert!(clean.contains(&new, 1, 0));
    let genome = Genome {
        genes: vec![Gene::pure(1), Gene::pure(0), Gene::pure(2)],
        identified: 1,
    };
    let mut e = Enc::new();
    write_genome(&mut e, &old, &genome);
    let decoded = read_genome(
        &mut Dec::new(&e.finish()),
        &new,
        &Fallbacks::default(),
        &mut RewriteLog::default(),
    )
    .unwrap();
    assert_eq!(decoded.genes, [Gene::pure(0), Gene::pure(0), Gene::pure(2)]);
    assert_eq!(decoded.identified, 2);
}

#[test]
fn fallback_rewrites_are_counted_only_after_a_valid_record() {
    let s = schema();
    let mut expanded = s.clone();
    expanded.loci[0].alleles.push(AlleleDef {
        id: "dew".into(),
        dominant: false,
    });
    let mut g = Genome {
        genes: vec![
            Gene {
                first: 0,
                second: 3,
            },
            Gene::pure(2),
            Gene::pure(1),
        ],
        identified: 5,
    };
    let mut e = Enc::new();
    write_genome(&mut e, &expanded, &g);
    let mut bytes = e.finish();
    let fb = Fallbacks([("dew".into(), "shade".into())].into());
    let mut log = RewriteLog::default();
    for n in 0..bytes.len() {
        assert!(read_genome(&mut Dec::new(&bytes[..n]), &s, &fb, &mut log).is_err());
    }
    assert!(read_genome(&mut Dec::new(&bytes), &s, &Fallbacks::default(), &mut log).is_err());
    assert!(log.rows.is_empty());
    g.genes[0].second = 1;
    let joined = bytes.repeat(10);
    let mut d = Dec::new(&joined);
    for _ in 0..10 {
        assert_eq!(read_genome(&mut d, &s, &fb, &mut log), Ok(g.clone()));
    }
    d.finish().unwrap();
    assert_eq!(log.rows, [(("dew".into(), "shade".into()), 10)].into());
    bytes[0] = 255;
    assert!(read_genome(&mut Dec::new(&bytes), &s, &fb, &mut log).is_err());
}

#[test]
fn little_endian_lengths_and_checked_reads() {
    let bytes = Enc::new()
        .u8(1)
        .u16(0xabc)
        .u32(0x30100)
        .u64(7)
        .str("苔")
        .bytes(&[0, 255])
        .finish();
    assert_eq!(&bytes[..7], &[1, 0xbc, 0xa, 0, 1, 3, 0]);
    let mut d = Dec::new(&bytes);
    assert_eq!(d.u8(), Ok(1));
    assert_eq!(d.u16(), Ok(0xabc));
    assert_eq!(d.u32(), Ok(0x30100));
    assert_eq!(d.u64(), Ok(7));
    assert_eq!(d.str(), Ok("苔"));
    assert!(d.finish().is_err());
    assert_eq!(d.bytes(), Ok([0, 255].as_slice()));
    assert_eq!(d.remaining(), 0);
    assert!(d.u8().is_err());
    assert!(Dec::new(&[255; 4]).bytes().is_err());
    assert!(Dec::new(&[1, 0, 0, 0, 255]).str().is_err());
}
