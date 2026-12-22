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

fn run(g: &mut VoxelGame, frames: usize) {
    for _ in 0..frames {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[cfg(feature = "factory")]
#[test]
fn every_placed_machine_block_is_registered_with_the_industry() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g, 300);
    let f = g.player().body.pos;
    let base = BlockPos::new(
        f.x.floor() as i32 + 2,
        f.y.floor() as i32 + 3,
        f.z.floor() as i32,
    );
    let names = ["press", "crusher", "lathe_t1"];
    for (i, n) in names.iter().enumerate() {
        let at = BlockPos::new(base.x, base.y, base.z + 2 * i as i32);
        let id = g.registry().lookup(&format!("base:{n}")).unwrap();
        g.set_block(at, id);
    }
    run(&mut g, 5);
    for (i, n) in names.iter().enumerate() {
        let at = BlockPos::new(base.x, base.y, base.z + 2 * i as i32);
        let usable = g
            .registry()
            .is_usable(g.registry().lookup(&format!("base:{n}")).unwrap());
        assert!(usable, "{n} 不可交互");
        assert!(g.industry().unwrap().is_machine(at), "{n} 没有登记到工业侧");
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

    /// 手里拿着机器，对着已放下的机器右键：打开窗口，不是再放一个。
    #[test]
    fn right_clicking_a_machine_while_holding_one_opens_it_in_either_mode() {
        let (items, _) = default_items().unwrap();
        for mode in [Mode::Survival, Mode::Creative] {
            let mut g = VoxelGame::new(7, cfg()).unwrap();
            let mut inv = PlayerInv::new();
            inv.sync(&items);
            inv.inv
                .set(0, Some(ItemStack::new(items.id("press").unwrap(), 3)));
            let mut s = Survival {
                inv: &mut inv,
                items: &items,
                mode,
            };
            let at = aim_down(&mut g, &mut s);
            let press = g.registry().lookup("base:press").unwrap();
            g.set_block(at, press);
            g.frame_with(&FrameInput::default(), 0.016, &mut s);
            let input = FrameInput {
                use_pressed: true,
                ..FrameInput::default()
            };
            let out = g.frame_with(&input, 0.016, &mut s);
            assert_eq!(out.opened, Some(at), "{mode:?}：右键冲压机应打开机器窗口");
            assert_eq!(s.inv.held().map(|x| x.count), Some(3), "没有多放一台");
        }
    }

    /// 手持原料右键直接放进机器，空手潜行右键收成品，都不开窗口。
    #[test]
    fn right_click_feeds_a_machine_and_sneak_click_collects_without_a_window() {
        let (items, _) = default_items().unwrap();
        let mut g = VoxelGame::new(7, cfg()).unwrap();
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        let at = aim_down(&mut g, &mut s);
        g.set_block(at, g.registry().lookup("base:press").unwrap());
        g.frame_with(&FrameInput::default(), 0.016, &mut s);
        let ind = g.industry().unwrap();
        let recipe = ind.shop.recipes_at(at).remove(0);
        let (need, product) = (recipe.inputs[0].0, recipe.outputs[0].0);
        let need = mw_items::ItemId(need);
        s.inv.inv.set(0, Some(ItemStack::new(need, 5)));

        let mut click = FrameInput {
            use_pressed: true,
            ..FrameInput::default()
        };
        let out = g.frame_with(&click, 0.016, &mut s);
        assert_eq!(out.opened, None, "放料时不开窗口");
        assert_eq!(s.inv.held(), None);

        let ind = g.industry().unwrap();
        ind.with_machine(at, |machine| machine.output.insert(product, 3));
        click.movement.sneak = true;
        let out = g.frame_with(&click, 0.016, &mut s);
        assert_eq!(out.opened, None);
        let got: u32 = (0..s.inv.inv.len())
            .filter_map(|i| s.inv.inv.get(i))
            .filter(|x| x.item.0 == product)
            .map(|x| x.count)
            .sum();
        assert_eq!(got, 3);
    }

    /// 流向扳手潜行右键复制配方，右键别的机器粘贴。
    #[test]
    fn the_flow_wrench_copies_a_recipe_choice_from_one_machine_to_the_next() {
        let (items, _) = default_items().unwrap();
        let mut g = VoxelGame::new(7, cfg()).unwrap();
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        inv.inv
            .set(0, Some(ItemStack::new(items.id("flow_tool").unwrap(), 1)));
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        let at = aim_down(&mut g, &mut s);
        g.set_block(at, g.registry().lookup("base:press").unwrap());
        g.frame_with(&FrameInput::default(), 0.016, &mut s);
        let ind = g.industry().unwrap();
        let id = ind.shop.recipes_at(at).remove(0).id;
        ind.set_machine_recipe(at, Some(id)).unwrap();

        let mut click = FrameInput {
            use_pressed: true,
            ..FrameInput::default()
        };
        click.movement.sneak = true;
        g.frame_with(&click, 0.016, &mut s);
        let ind = g.industry().unwrap();
        ind.set_machine_recipe(at, None).unwrap();

        click.movement.sneak = false;
        let out = g.frame_with(&click, 0.016, &mut s);
        assert_eq!(out.opened, None, "粘贴时不开窗口");
        let ind = g.industry().unwrap();
        let chosen = ind.read_machine(at, |machine| machine.recipe_choice());
        assert_eq!(chosen.flatten(), Some(id));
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
        click.movement.sneak = true;
        g.frame_with(&click, 0.016, &mut s);
        g.industry()
            .unwrap()
            .with_machine(at, |machine| machine.set_faces(0));
        click.movement.sneak = false;
        g.frame_with(&click, 0.016, &mut s);
        assert_eq!(faces(&mut g), 1 << 4, "粘贴带回各面设置");
    }

    /// 右键储能柜有窗口可开。
    #[test]
    fn right_clicking_a_battery_asks_for_its_window() {
        let (items, _) = default_items().unwrap();
        let mut g = VoxelGame::new(7, cfg()).unwrap();
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        let at = aim_down(&mut g, &mut s);
        g.set_block(at, g.registry().lookup("base:battery").unwrap());
        g.frame_with(&FrameInput::default(), 0.016, &mut s);
        assert!(g.industry().unwrap().storage_status(at).is_some());
        let click = FrameInput {
            use_pressed: true,
            ..FrameInput::default()
        };
        let out = g.frame_with(&click, 0.016, &mut s);
        assert_eq!(out.opened, Some(at));
    }

    /// 没搭完的控制器空手右键列出缺料。
    #[test]
    fn an_unfinished_controller_opens_its_missing_list() {
        let (items, _) = default_items().unwrap();
        let mut g = VoxelGame::new(7, cfg()).unwrap();
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        let at = aim_down(&mut g, &mut s);
        g.set_block(at, g.registry().lookup("base:kiln_ctrl").unwrap());
        g.frame_with(&FrameInput::default(), 0.016, &mut s);
        let plan = g.structure_plan(at).expect("控制器被跟踪");
        assert!(plan.iter().any(|c| c.pos == at && c.ok));
        assert_eq!(plan.iter().filter(|c| !c.ok).count(), 16);
        let click = FrameInput {
            use_pressed: true,
            ..FrameInput::default()
        };
        let out = g.frame_with(&click, 0.016, &mut s);
        assert_eq!(out.opened, Some(at));
    }
}
