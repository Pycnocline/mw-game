//! 炸到大水体的缺口由服务端灌满。

use super::*;

#[test]
fn a_crater_beside_deep_water_fills_up_on_the_server() {
    let water = BlockId(6);
    let bomb = [9, 8, 8];
    let mut put = vec![(bomb, CHARGE)];
    for x in 0..8 {
        for y in 0..16 {
            for z in 0..16 {
                put.push(([x, y, z], water));
            }
        }
    }
    let mut st = host(1, &put);
    st.ignite_charges(P, &[bomb], 50).unwrap();
    run(&mut st, 120);
    assert_eq!(at(&st, bomb), water, "坑心灌满");
    assert_eq!(holes(&st, ChunkPos::new(0, 0, 0)), 0, "没有干格子");
}
