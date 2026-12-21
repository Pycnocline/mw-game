//! 正式二进制里打开遗迹档案柜：命令回执经宿主写进打开者的勘探层。

use mw_mod_worldext::{Generators, EXTENDED};
use mw_world::{BlockRegistry, ChunkPos, LocalPos};
use std::process::Command;

const SEED: i64 = 17;

/// 第 1 层档案柜的位置：按罗盘用的锚点查询取一座遗迹，在生成结果里找出柜子。
fn first_cabinet(gen: &Generators) -> [i64; 3] {
    let anchor = gen.ruin_remnants(EXTENDED, [0, 0], 600)[0];
    let cabinet = gen.blocks().lookup("base:ruin_archive").unwrap();
    let chunk = |v: i64| v.div_euclid(16) as i32;
    for cy in 0..8 {
        for cz in chunk(anchor[1] - 9)..=chunk(anchor[1] + 9) {
            for cx in chunk(anchor[0] - 9)..=chunk(anchor[0] + 9) {
                let c = gen
                    .load_or_generate(EXTENDED, "home", ChunkPos::new(cx, cy, cz), None)
                    .unwrap();
                for i in 0..16u8 {
                    for j in 0..16u8 {
                        for k in 0..16u8 {
                            if c.get(LocalPos::new(i, j, k)) == cabinet {
                                return [
                                    i64::from(cx) * 16 + i64::from(i),
                                    i64::from(cy) * 16 + i64::from(j),
                                    i64::from(cz) * 16 + i64::from(k),
                                ];
                            }
                        }
                    }
                }
            }
        }
    }
    panic!("遗迹里没有档案柜");
}

#[test]
fn opening_a_cabinet_marks_three_deposits_once() {
    let gen = Generators::for_host(SEED, None, &mw_mod_structure::KILN_BLOCKS).unwrap();
    let [x, y, z] = first_cabinet(&gen);
    let dir = std::env::temp_dir().join(format!("mw-archive-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let run = |log: String, ok: bool| {
        std::fs::write(dir.join("commands"), log).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_mw-headless"))
            .current_dir(&dir)
            .args(["--modules", "all", "--log", "commands", "--seed", "17"])
            .output()
            .unwrap();
        assert_eq!(out.status.success(), ok, "{out:?}");
        String::from_utf8(out.stdout).unwrap()
    };
    let open = format!("0 1 1 0 base:worldext archive {x} {y} {z}");
    let out = run(open.clone(), true);
    assert!(out.contains("player=1 deposits=3"), "{out}");
    assert_eq!(out, run(open, true));
    run(
        format!("0 1 1 0 base:worldext archive {x} {} {z}", y + 40),
        false,
    );
    let _ = std::fs::remove_dir_all(&dir);
}
