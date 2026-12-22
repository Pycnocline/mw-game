//! 手持工具和机器对着机器的右键：切面、复制设置、原地换档。

#![cfg(feature = "factory")]

use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

#[cfg(feature = "factory")]
mod aim {
    use super::*;
    use mw_items::{ItemStack, PlayerInv};
    use mw_play::default_items;
    use mw_play::{Mode, Survival};

    fn aim_down(g: &mut VoxelGame, s: &mut Survival) -> BlockPos {
        let look = FrameInput {
            mouse_delta: glam::Vec2::new(0., 4000.),
            ..FrameInput::default()
        };
        g.frame_with(&look, 0.016, s);
        for _ in 0..400 {
            let out = g.frame_with(&FrameInput::default(), 0.016, s);
            let cell = out
                .target
                .map(|h| BlockPos::new(h.cell.x, h.cell.y, h.cell.z));
            if let Some(p) = cell.filter(|&p| g.block(p).is_some()) {
                return p;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("没有瞄准到方块");
    }

    /// 手里拿流向扳手、没复制过设置时，右键点到的面换一种进出；潜行复制后右键粘到别处。
    #[test]
    fn the_flow_wrench_turns_the_clicked_face_and_copies_it() {
        let (items, _) = default_items().unwrap();
        let mut g = VoxelGame::new(7, cfg()).unwrap();
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        inv.inv.set(
            inv.selected,
            Some(ItemStack::new(items.id("flow_tool").unwrap(), 1)),
        );
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        // 出生点的视线起点可能在实心格里（没有面可言），先挖掉再瞄下面那格。
        let first = aim_down(&mut g, &mut s);
        g.set_block(first, mw_world::AIR);
        g.frame_with(&FrameInput::default(), 0.016, &mut s);
        let at = aim_down(&mut g, &mut s);
        g.set_block(at, g.registry().lookup("base:crusher").unwrap());
        g.frame_with(&FrameInput::default(), 0.016, &mut s);
        let faces = |g: &mut VoxelGame| {
            let ind = g.industry().unwrap();
            ind.read_machine(at, |machine| machine.faces()).unwrap()
        };
        let mut click = FrameInput {
            use_pressed: true,
            ..FrameInput::default()
        };
        let out = g.frame_with(&click, 0.016, &mut s);
        assert_eq!(out.opened, None, "扳手切面时不开窗口");
        // 视线朝下，点到的是顶面（面号 2）。
        assert_eq!(faces(&mut g), 1 << 4);
        let shown = g.face_marks();
        let shown: Vec<_> = shown.iter().map(|m| (m.cell, m.faces)).collect();
        assert_eq!(shown, [([at.x, at.y, at.z], 1 << 4)], "画面读得到改过的面");
        click.movement.sneak = true;
        g.frame_with(&click, 0.016, &mut s);
        g.industry()
            .unwrap()
            .with_machine(at, |machine| machine.set_faces(0));
        click.movement.sneak = false;
        g.frame_with(&click, 0.016, &mut s);
        assert_eq!(faces(&mut g), 1 << 4, "粘贴带回各面设置");
    }

    /// 手持更高档的同种机器右键旧机器：原地换上，料和面设置都在，旧机器回背包。
    #[test]
    fn a_higher_tier_in_hand_replaces_the_machine_and_keeps_its_contents() {
        let (items, _) = default_items().unwrap();
        let mut g = VoxelGame::new(7, cfg()).unwrap();
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        let id = |key: &str| items.id(key).unwrap();
        inv.inv
            .set(inv.selected, Some(ItemStack::new(id("crusher_t2"), 1)));
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        let at = aim_down(&mut g, &mut s);
        g.set_block(at, g.registry().lookup("base:crusher").unwrap());
        g.frame_with(&FrameInput::default(), 0.016, &mut s);
        let ore = id("stone").0;
        g.industry().unwrap().with_machine(at, |machine| {
            machine.input.insert(ore, 3);
            machine.set_face_mode(2, mw_machine::FaceMode::In);
        });
        let click = FrameInput {
            use_pressed: true,
            ..FrameInput::default()
        };
        let out = g.frame_with(&click, 0.016, &mut s);
        assert_eq!(out.opened, None);
        g.frame_with(&FrameInput::default(), 0.016, &mut s);
        assert_eq!(g.block(at), g.registry().lookup("base:crusher_t2"));
        let kept = g
            .industry()
            .unwrap()
            .read_machine(at, |machine| (machine.input.count(ore), machine.faces()));
        assert_eq!(kept, Some((3, 1 << 4)));
        assert_eq!(s.inv.inv.count(id("crusher")), 1);
        assert_eq!(s.inv.inv.count(id("crusher_t2")), 0);
    }
}
