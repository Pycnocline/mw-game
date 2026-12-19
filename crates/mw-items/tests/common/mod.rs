//! 只为堆叠与载荷测试提供一组固定的名称和编号。

pub(super) fn reg() -> mw_items::ItemRegistry {
    mw_items::ItemRegistry::from_json(
        r#"{"items":[
            {"key":"chest","name":"容器","category":"block"},
            {"key":"dirt","name":"样本甲","category":"material"},
            {"key":"iron_ingot","name":"样本乙","category":"material"}
        ]}"#,
    )
    .unwrap()
}
