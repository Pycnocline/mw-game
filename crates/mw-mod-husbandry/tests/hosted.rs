//! 按位置托管的蜂箱站点：与单实例系统同样的数量，分步推进与存档往返一致，操作按箱型过滤。
use mw_mod_husbandry::ApiarySite;
use mw_runtime::sites::Site;

fn industrial(steps: &[u64]) -> ApiarySite {
    let mut s = ApiarySite::place(&["industrial"]).unwrap();
    for (op, args) in [
        ("apiary", vec!["power", "10"]),
        ("apiary", vec!["module", "add", "sieve"]),
        ("apiary", vec!["queen", "field", "field"]),
    ] {
        s.edit(op, &args).unwrap();
    }
    let mut at = 0;
    for &t in steps {
        s.advance(at, t, 7);
        at = t;
    }
    s
}

#[test]
fn an_industrial_site_matches_the_single_instance_numbers() {
    // 与 contract 测试同一场景：五周期 2 件蜂巢，筛粉模块下花粉团 3 件。
    let s = industrial(&[100_000]);
    let v = s.view();
    assert_eq!(v.outputs["base:comb_field"], 2);
    assert_eq!(v.outputs["base:pollen_cluster"], 3);
}

#[test]
fn stepping_and_reloading_do_not_change_the_result() {
    let one = industrial(&[100_000]);
    let many = industrial(&[20_000, 40_000, 60_000, 80_000, 100_000]);
    assert_eq!(one.encode(), many.encode());
    let back = ApiarySite::decode(&one.encode()).unwrap();
    assert_eq!(back.encode(), one.encode());
    assert_eq!(back.view(), one.view());
}

#[test]
fn each_box_type_only_takes_its_own_commands() {
    let mut wood = ApiarySite::place(&["wood"]).unwrap();
    assert!(wood.edit("apiary", &["power", "8"]).is_err());
    assert!(wood.edit("queen", &["field", "field"]).is_ok());
    let mut ind = ApiarySite::place(&["industrial"]).unwrap();
    assert!(ind.edit("queen", &["field", "field"]).is_err());
    assert!(ApiarySite::place(&["bogus"]).is_err());
    assert!(wood.delay_ms(0).is_some());
}
