// 只读查表：某级某坐标的探针下标。`table_key`、`table_value` 由各通道给出。
fn find(c: u32, v: vec3<i32>) -> u32 {
    let key = probe_key(v);
    var slot = home(key);
    for (var i = 0u; i < 24u; i++) {
        let got = table_key(c * TABLE + slot);
        if (got == key) {
            return table_value(c * TABLE + slot);
        }
        if (got == 0u) {
            break;
        }
        slot = (slot + 1u) & (TABLE - 1u);
    }
    return NONE;
}
