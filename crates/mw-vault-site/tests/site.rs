use mw_vault::channels::Verdict;
use mw_vault::media::{Medium, Store};
use mw_vault::register_vault_blocks;
use mw_vault::vault::Stock;
use mw_vault_site::{Racks, Role, Site};
use mw_world::{BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Face, Registry, World};

struct Rig {
    world: World,
    reg: Registry,
    site: Site,
}

impl Rig {
    fn new() -> Self {
        let mut reg = Registry::new();
        let mut stone = BlockDef::solid("base:stone", 1);
        stone.textures = [1; 6];
        reg.register(stone).unwrap();
        register_vault_blocks(&mut reg).unwrap();
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
        let site = Site::new(&reg);
        Self { world, reg, site }
    }

    fn put(&mut self, name: &str, at: [i32; 3]) -> BlockPos {
        let pos = BlockPos::new(at[0], at[1], at[2]);
        let id = self.reg.lookup(&format!("base:vault_{name}")).unwrap();
        self.world.set_block(pos, id);
        self.sync();
        pos
    }

    fn sync(&mut self) {
        let ev = self.world.drain_events();
        self.site.apply(&self.world, &ev);
    }
}

#[test]
fn small_net_takes_six_devices_and_names_the_seventh() {
    let mut r = Rig::new();
    for x in 0..8 {
        r.put("line_trunk", [x, 0, 0]);
    }
    let terms: Vec<_> = (0..7).map(|x| r.put("term", [x, 1, 0])).collect();
    let v = r.site.verdicts();
    assert!(terms[..6].iter().all(|p| v[p].online()));
    assert_eq!(v[&terms[6]], Verdict::NeedsController);
    r.put("hub_core", [8, 0, 0]);
    assert!(r.site.verdicts().values().all(Verdict::online));
}

#[test]
fn breaking_a_cable_cuts_the_device_off() {
    let mut r = Rig::new();
    r.put("line_light", [0, 0, 0]);
    let t = r.put("term", [1, 1, 0]);
    r.put("line_light", [1, 0, 0]);
    assert!(r.site.online(t));
    r.world.set_block(BlockPos::new(1, 0, 0), mw_world::AIR);
    r.world.set_block(BlockPos::new(0, 0, 0), mw_world::AIR);
    r.sync();
    assert_eq!(r.site.verdicts()[&t], Verdict::Unreachable);
    assert_eq!(r.site.role_at(BlockPos::new(0, 0, 0)), None);
    assert!(matches!(r.site.role_at(t), Some(Role::Device(_))));
}

#[test]
fn chunk_load_picks_up_existing_blocks_and_ids_stay_stable() {
    let mut r = Rig::new();
    let a = r.put("term", [3, 3, 3]);
    let id = r.site.device_id(a).unwrap();
    let ev = vec![mw_world::WorldEvent::ChunkLoaded(ChunkPos::new(0, 0, 0))];
    r.site.apply(&r.world, &ev);
    assert_eq!(r.site.device_id(a), Some(id), "a rescan keeps the id");
    let b = r.put("term", [4, 3, 3]);
    assert!(r.site.device_id(b).unwrap() > id);
}

fn names(k: u32) -> Option<String> {
    (k < 100).then(|| format!("item_{k}"))
}

fn keys(n: &str) -> Option<u32> {
    n.strip_prefix("item_")?.parse().ok().filter(|&k| k < 100)
}

#[test]
fn racks_assemble_store_and_persist() {
    let rack = BlockPos::new(1, 2, 3);
    let mut racks = Racks::new();
    let mut disk = Store::disk(Medium::Item, 2).unwrap().with_priority(3);
    disk.insert(5, 700);
    racks.insert(rack, 0, disk).unwrap();
    racks
        .insert(rack, 1, Store::disk(Medium::Fluid, 1).unwrap())
        .unwrap();
    assert!(
        racks
            .insert(rack, 1, Store::disk(Medium::Item, 1).unwrap())
            .is_err(),
        "slot taken"
    );
    assert!(
        racks
            .insert(rack, 8, Store::disk(Medium::Item, 1).unwrap())
            .is_err(),
        "no such slot"
    );

    let mut vault = racks.net(&[rack].into()).unwrap();
    assert_eq!(vault.total(Medium::Item, 5), 700);
    assert_eq!(vault.extract(Medium::Item, 5, 200), 200);
    vault.insert(Medium::Item, 6, 40);
    assert_eq!(racks.disk(rack, 0).unwrap().count(5), 500);

    let bytes = racks.save(&names);
    let mut back = Racks::new();
    assert_eq!(back.load(&bytes, &keys), Ok(0));
    assert_eq!(back.disks_in(rack), 2);
    let d = back.disk(rack, 0).unwrap();
    assert_eq!((d.count(5), d.count(6), d.priority), (500, 40, 3));
    assert_eq!(back.save(&names), bytes, "saving again is byte-identical");

    // 按盘架分条的写法读回同样的内容；坏条目整体拒绝，原状态不变。
    let mut entries = racks.entries(&names);
    let mut paged = Racks::new();
    assert_eq!(paged.load_entries(&entries, &keys), Ok(0));
    assert_eq!(paged.save(&names), bytes);
    entries[0].1.push(0);
    assert!(paged.load_entries(&entries, &keys).is_err());
    assert_eq!(paged.save(&names), bytes);
}

#[test]
fn load_drops_unknown_items_and_rejects_garbage() {
    let rack = BlockPos::new(0, 0, 0);
    let mut racks = Racks::new();
    let mut disk = Store::disk(Medium::Item, 1).unwrap();
    disk.insert(7, 10);
    disk.insert(8, 20);
    racks.insert(rack, 0, disk).unwrap();
    let bytes = racks.save(&names);
    let mut back = Racks::new();
    let only_seven = |n: &str| keys(n).filter(|&k| k == 7);
    assert_eq!(back.load(&bytes, &only_seven), Ok(1));
    assert_eq!(back.disk(rack, 0).unwrap().count(7), 10);
    assert_eq!(back.disk(rack, 0).unwrap().count(8), 0);
    assert!(back.load(&bytes[..bytes.len() - 3], &keys).is_err());
    assert!(back.load(&[9], &keys).is_err());
    assert_eq!(
        back.disks_in(rack),
        1,
        "a failed load leaves the state alone"
    );
    assert_eq!(racks.take_all(rack).len(), 1);
    assert_eq!(racks.disks_in(rack), 0);
}

#[test]
fn a_terminal_sees_only_the_online_racks_of_its_own_network() {
    let mut r = Rig::new();
    for x in 0..4 {
        r.put("line_trunk", [x, 0, 0]);
    }
    r.put("hub_core", [4, 0, 0]);
    let term = r.put("term", [0, 1, 0]);
    let a = r.put("rack", [1, 1, 0]);
    let b = r.put("rack", [3, 1, 0]);
    // 另一张互不相连的网。
    r.put("line_trunk", [0, 0, 10]);
    r.put("hub_core", [1, 0, 10]);
    let far = r.put("rack", [0, 1, 10]);
    assert_eq!(r.site.racks_for(term), vec![a, b]);
    assert!(!r.site.racks_for(term).contains(&far));
    assert!(r.site.racks_for(far).is_empty(), "a rack is not a terminal");
    r.world.set_block(BlockPos::new(2, 0, 0), mw_world::AIR);
    r.sync();
    assert_eq!(
        r.site.racks_for(term),
        vec![a],
        "the cut leaves only the near rack"
    );
}

#[test]
fn usage_names_the_devices_left_off_from_any_block_of_the_network() {
    let mut r = Rig::new();
    for x in 0..8 {
        r.put("line_light", [x, 0, 0]);
    }
    let terms: Vec<_> = (0..7).map(|x| r.put("term", [x, 1, 0])).collect();
    let usage = r.site.usage_at(BlockPos::new(3, 0, 0)).unwrap();
    assert_eq!((usage.used, usage.total), (6, 6));
    assert_eq!(r.site.device_pos(usage.offline[0]), Some(terms[6]));
    assert_eq!(r.site.usage_at(terms[6]), Some(usage));
    r.put("hub_core", [8, 0, 0]);
    let usage = r.site.usage_at(terms[0]).unwrap();
    assert_eq!((usage.used, usage.total, usage.offline.len()), (7, 32, 0));
}

#[test]
fn a_cut_face_separates_the_cable_until_toggled_back_and_survives_a_save() {
    let mut r = Rig::new();
    let a = r.put("line_light", [0, 0, 0]);
    let b = r.put("line_light", [1, 0, 0]);
    let term = r.put("term", [0, 1, 0]);
    let far = r.put("term", [2, 0, 0]);
    assert!(r.site.online(term) && r.site.online(far));
    assert_eq!(r.site.toggle_cut(a, Face::PosX), Some(true));
    r.site.sync_cuts(&mut r.world);
    assert_eq!(mw_world::connection_mask(&r.world, &r.reg, a) & 1, 0);
    assert_eq!(r.site.usage_at(a).unwrap().used, 1, "两半各成一张网");
    assert_eq!(r.site.usage_at(b).unwrap().used, 1);
    let saved = r.site.save_cuts();
    // 从任一侧都能接回。
    assert_eq!(r.site.toggle_cut(b, Face::NegX), Some(false));
    assert_eq!(r.site.usage_at(a).unwrap().used, 2);
    r.site.load_cuts(&saved).unwrap();
    assert_eq!(r.site.usage_at(a).unwrap().used, 1);
    assert!(r.site.load_cuts(&saved[1..]).is_err());
    // 设备那一面也能断。
    assert_eq!(r.site.toggle_cut(a, Face::PosY), Some(true));
    assert_eq!(r.site.verdicts()[&term], Verdict::Unreachable);
    // 拆掉线缆后断面清除。
    r.world.set_block(a, mw_world::AIR);
    r.sync();
    assert_eq!(r.site.cut_mask(a), 0);
}
