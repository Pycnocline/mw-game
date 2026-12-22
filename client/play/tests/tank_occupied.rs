//! 铸造机罐里剩着别的铁水时，提示写明剩的是什么；照提示拆下重放，罐就空了。

#![cfg(feature = "factory")]

mod arena_kit;

use mw_play::{default_items, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};

fn frames(g: &mut VoxelGame, n: usize) {
    for _ in 0..n {
        g.frame(&FrameInput::default(), 0.05);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

fn held(g: &mut VoxelGame, at: BlockPos) -> Option<(u32, u32)> {
    let read = |m: &mw_machine::Machine| m.tanks_in[0].read().unwrap().contents();
    g.industry().unwrap().read_machine(at, read).unwrap()
}

#[test]
fn a_leftover_melt_is_named_and_replacing_the_caster_clears_it() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 2,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::open(None, 303, cfg).unwrap();
    frames(&mut g, 180);
    arena_kit::flatten(&mut g);
    let (items, _) = default_items().unwrap();
    let feet = g.player().body.pos.floor().as_ivec3();
    let at = BlockPos::new(feet.x + 3, feet.y, feet.z);
    let caster = g.registry().lookup("base:caster_t2").unwrap();
    g.set_block(at, caster).unwrap();
    frames(&mut g, 10);

    // 两条配方要的铁水不同：罐里装甲的，点选乙。
    let ind = g.industry().unwrap();
    let melts: Vec<(u32, u32)> = ind
        .shop
        .recipes_at(at)
        .iter()
        .filter_map(|r| Some((r.id, r.fluids.inputs.first()?.0)))
        .collect();
    let (_, left) = melts[0];
    let &(other, _) = melts.iter().find(|melt| melt.1 != left).unwrap();
    ind.with_machine(at, |unit| {
        unit.tanks_in[0].write().unwrap().fill(left, 100).unwrap();
    });
    ind.set_machine_recipe(at, Some(other)).unwrap();
    frames(&mut g, 10);
    let says = g.machine_status(at, &items).unwrap();
    assert!(says.contains("罐里还剩"), "{says}");
    assert_eq!(held(&mut g, at), Some((left, 100)));

    g.set_block(at, AIR);
    frames(&mut g, 10);
    g.set_block(at, caster).unwrap();
    frames(&mut g, 10);
    assert_eq!(held(&mut g, at), None, "拆下重放后罐是空的");
}
