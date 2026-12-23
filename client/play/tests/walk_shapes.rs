//! 不满一格的实心方块：挡人的盒子和看到、点到的是同一份，服务端登记的那份也要一致。
//!
//! 清单在 `network/src/authority/block_table/walk_shapes.txt` 与 `walk_links.txt`
//! （权威端不读资源包）。改了默认资源包或代码里的外形后，用
//! `MW_WRITE_SHAPES=1 cargo test --test walk_shapes` 重写。
#![cfg(feature = "factory")]
use mw_play::VoxelGame;
use mw_scene::voxel::{models::Models, parts_spec::Templates};
use mw_stream::StreamConfig;
use mw_world::walk::{is_barrier, raise_barrier, walk_boxes};
use mw_world::{
    selection_boxes, Aabb, Arms, BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos,
    PartBox, PartsShape, Shape, Tilt, World,
};
use std::collections::BTreeMap;
use std::sync::Arc;

const LIST: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../network/src/authority/block_table/walk_shapes.txt"
);
const LINKS: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../network/src/authority/block_table/walk_links.txt"
);

fn pack_models() -> Models {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/packs/default/");
    let read = |f: &str| std::fs::read_to_string(format!("{dir}{f}")).unwrap();
    let templates = Templates::parse(&read("models/templates.json")).unwrap();
    Models::from_pack(&templates, &read("blocks.json"), &mw_play::conduit_group).unwrap()
}

fn open() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    VoxelGame::open_with(&pack_models(), None, 7, cfg).unwrap()
}

fn fmt_boxes(boxes: &[Aabb]) -> String {
    let boxes: Vec<String> = boxes
        .iter()
        .map(|b| {
            let n: Vec<String> = b.min.iter().chain(&b.max).map(u8::to_string).collect();
            n.join(" ")
        })
        .collect();
    boxes.join(";")
}

fn line(name: &str, boxes: &[Aabb]) -> String {
    format!("{name}\t{}\n", fmt_boxes(boxes))
}

fn fmt_arms(arms: &Arms) -> String {
    let dirs: Vec<String> = arms
        .boxes
        .iter()
        .map(|list| {
            let boxes: Vec<Aabb> = list.iter().map(|p| p.tilt.bounds(&p.aabb)).collect();
            fmt_boxes(&boxes)
        })
        .collect();
    dirs.join("|")
}

fn parse_box(text: &str) -> Option<Aabb> {
    let mut n = text.split(' ').map(str::parse::<u8>);
    let mut next = || n.next()?.ok();
    Some(Aabb::new(
        [next()?, next()?, next()?],
        [next()?, next()?, next()?],
    ))
}

fn part_box(aabb: Aabb) -> PartBox {
    PartBox {
        aabb,
        textures: [0; 6],
        tilt: Tilt::NONE,
        glow: false,
        flame: false,
    }
}

/// 照权威端的读法只凭两份清单重建一套注册表，用来核对连接后的盒子与客户端逐格一致。
struct ListRegistry {
    defs: Vec<BlockDef>,
    ids: BTreeMap<String, BlockId>,
}

impl BlockRegistry for ListRegistry {
    fn def(&self, id: BlockId) -> Option<&BlockDef> {
        self.defs.get(id.0 as usize)
    }

    fn lookup(&self, name: &str) -> Option<BlockId> {
        self.ids.get(name).copied()
    }

    fn len(&self) -> usize {
        self.defs.len()
    }
}

fn rebuild_from_lists(real: &dyn BlockRegistry, shapes: &str, links: &str) -> ListRegistry {
    let core: BTreeMap<&str, Vec<Aabb>> = shapes
        .lines()
        .filter_map(|l| {
            let (name, rest) = l.split_once('\t')?;
            Some((name, rest.split(';').filter_map(parse_box).collect()))
        })
        .collect();
    let mut arm_sets: BTreeMap<usize, [Vec<Aabb>; 6]> = BTreeMap::new();
    let mut parts: BTreeMap<&str, (u8, usize)> = BTreeMap::new();
    let mut link_map: BTreeMap<&str, u32> = BTreeMap::new();
    for line in links.lines() {
        let cols: Vec<&str> = line.split('\t').collect();
        match cols.as_slice() {
            ["arm", id, dirs] => {
                let parsed: Vec<Vec<Aabb>> = dirs
                    .split('|')
                    .map(|d| d.split(';').filter_map(parse_box).collect())
                    .collect();
                arm_sets.insert(id.parse().unwrap(), parsed.try_into().unwrap());
            }
            ["part", name, group, arm_id] => {
                parts.insert(name, (group.parse().unwrap(), arm_id.parse().unwrap()));
            }
            ["link", name, mask] => {
                link_map.insert(name, u32::from_str_radix(mask, 16).unwrap());
            }
            _ => panic!("无法识别的清单行：{line}"),
        }
    }
    let mut defs = Vec::with_capacity(real.len());
    let mut ids = BTreeMap::new();
    for i in 0..real.len() {
        let src = real.def(BlockId(i as u32)).unwrap();
        let mut def = BlockDef::solid(&src.name, 0);
        def.solid = src.solid;
        def.link_groups = link_map.get(src.name.as_str()).copied().unwrap_or(0);
        if let Some(boxes) = core.get(src.name.as_str()) {
            if let Some(&(group, arm_id)) = parts.get(src.name.as_str()) {
                let arms = Arms {
                    group,
                    boxes: std::array::from_fn(|d| {
                        arm_sets[&arm_id][d].iter().copied().map(part_box).collect()
                    }),
                };
                let body = boxes.iter().copied().map(part_box).collect();
                def.shape = Shape::Parts(Arc::new(PartsShape::new(body, Some(arms)).unwrap()));
            } else {
                def.shape = Shape::Boxes(boxes.clone().into());
            }
        }
        ids.insert(src.name.clone(), BlockId(i as u32));
        defs.push(def);
    }
    ListRegistry { defs, ids }
}

fn check_file(path: &str, text: &str) {
    if std::env::var_os("MW_WRITE_SHAPES").is_some() {
        std::fs::write(path, text).unwrap();
    }
    let saved = std::fs::read_to_string(path).unwrap().replace('\r', "");
    for (got, want) in text.lines().zip(saved.lines()) {
        assert_eq!(got, want, "{path}");
    }
    assert_eq!(text.lines().count(), saved.lines().count(), "{path}");
}

#[test]
fn partial_blocks_collide_where_they_are_drawn_and_the_server_agrees() {
    let game = open();
    let reg = game.registry();
    let pos = BlockPos::new(4, 4, 4);
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    let mut list = Vec::new();
    let mut arm_ids: BTreeMap<String, usize> = BTreeMap::new();
    let mut arm_lines = Vec::new();
    let mut part_lines = Vec::new();
    let mut link_lines = Vec::new();
    for id in (0..reg.len()).map(|i| BlockId(i as u32)) {
        let def = reg.def(id).unwrap();
        if def.link_groups != 0 {
            link_lines.push(format!("link\t{}\t{:x}\n", def.name, def.link_groups));
        }
        if !def.solid || matches!(def.shape, Shape::Full) {
            continue;
        }
        world.set_block(pos, id);
        let walk = walk_boxes(&world, reg, pos).expect(&def.name);
        let Some(seen) = selection_boxes(&world, reg, pos) else {
            panic!("{}：不满一格却没有点选盒子", def.name);
        };
        // 开着的门让开，不用登记。
        if walk.is_empty() {
            assert!(def.name.ends_with("_open"), "{}", def.name);
            continue;
        }
        let expected: Vec<Aabb> = match is_barrier(&def.name) {
            true => seen.iter().copied().map(raise_barrier).collect(),
            false => seen.clone(),
        };
        assert_eq!(walk, expected, "{}", def.name);
        list.push(line(&def.name, &seen));
        if let Shape::Parts(shape) = &def.shape {
            if let Some(arms) = shape.arms() {
                let key = fmt_arms(arms);
                let next_id = arm_ids.len();
                let arm_id = *arm_ids.entry(key.clone()).or_insert_with(|| {
                    arm_lines.push(format!("arm\t{next_id}\t{key}\n"));
                    next_id
                });
                part_lines.push(format!("part\t{}\t{}\t{arm_id}\n", def.name, arms.group));
            }
        }
    }
    list.sort();
    part_lines.sort();
    link_lines.sort();
    let shapes_text = list.concat();
    let links_text = [arm_lines, part_lines, link_lines]
        .into_iter()
        .flatten()
        .collect::<String>();
    check_file(LIST, &shapes_text);
    check_file(LINKS, &links_text);

    // 用两份清单重建出来的注册表，在孤立、六面同类、相邻石头/栅栏门/机器时均须与客户端一致。
    let rebuilt = rebuild_from_lists(reg, &shapes_text, &links_text);
    let stone = reg.lookup("base:stone").unwrap();
    let gate = reg.lookup("base:fence_gate_wood").unwrap();
    let press = reg.lookup("base:press").unwrap();
    let mut connected_count = 0;
    for id in (0..reg.len()).map(|i| BlockId(i as u32)) {
        let def = reg.def(id).unwrap();
        if !def.solid || matches!(def.shape, Shape::Full) {
            continue;
        }
        let mut isolated = World::new();
        isolated.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
        isolated.set_block(pos, id);
        let iso = walk_boxes(&isolated, reg, pos);
        assert_eq!(walk_boxes(&isolated, &rebuilt, pos), iso, "{}", def.name);

        for nb in [id, stone, gate, press] {
            let mut w = World::new();
            w.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
            w.set_block(pos, id);
            for f in mw_world::Face::ALL {
                w.set_block(pos.neighbor(f), nb);
            }
            let want = walk_boxes(&w, reg, pos);
            if nb == id && want != iso {
                connected_count += 1;
            }
            assert_eq!(walk_boxes(&w, &rebuilt, pos), want, "{}", def.name);
        }
    }
    assert!(
        connected_count >= 75,
        "连接后增大的方块数：{connected_count}"
    );
}
