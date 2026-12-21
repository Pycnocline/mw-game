//! 设备跨区块、其中一块流出时，设备状态不能丢。
mod incinerator_kit;

use incinerator_kit::*;
use mw_world::{Chunk, ChunkPos, WorldEvent, AIR};

/// 烟囱所在区块流出、远处又来了一块纯地形时，炉子还在原地：存着的能量不能因此清零。
/// 单机宿主把纯地形区块从设备事件里滤掉，分批或同批到都要守住。
#[test]
fn the_plant_keeps_its_energy_when_terrain_loads_while_the_chunk_over_it_is_away() {
    for together in [false, true] {
        let mut s = Site::open(None);
        s.build();
        s.insert(ITEM_IN, "plastic_scrap", 7);
        s.run(50, 2_000);
        let before = s.buffered();
        assert!(before > 0);
        let feed = |s: &mut Site, device_events: &[WorldEvent]| {
            let events = s.world.drain_events();
            s.state
                .on_events_with_chests(&s.world, device_events, &events, &mut s.chests);
        };
        let chunk = s.world.remove_chunk(ABOVE).unwrap();
        let gone = [WorldEvent::ChunkUnloaded(ABOVE)];
        if !together {
            feed(&mut s, &gone);
        }
        s.world
            .insert_chunk(ChunkPos::new(5, 0, 0), Chunk::filled(AIR));
        feed(&mut s, if together { &gone } else { &[] });
        assert_eq!(s.buffered(), before, "同批：{together}");
        s.world.insert_chunk(ABOVE, chunk);
        feed(&mut s, &[WorldEvent::ChunkLoaded(ABOVE)]);
        assert_eq!(s.buffered(), before, "同批：{together}");
    }
}
