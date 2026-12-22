//! 炼油化工厂端到端：原油和催化剂进厂，残油、重油、石脑油、氢都留在厂里接着用，
//! 出来的是轻油、燃料油、沥青和塑料板。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_mod_plant::Stall;
use mw_world::BlockPos;

const TERMINAL: BlockPos = BlockPos::new(8, 3, 5);
const CRUDE: BlockPos = BlockPos::new(1, 2, 3);
const CATALYST: BlockPos = BlockPos::new(1, 2, 5);
const PLASTIC: BlockPos = BlockPos::new(13, 2, 3);
/// 三种液体产物各一个出料口。
const TANKS: [BlockPos; 3] = [
    BlockPos::new(13, 2, 5),
    BlockPos::new(13, 2, 6),
    BlockPos::new(13, 2, 7),
];

const DEVICES: [&str; 5] = [
    "refinery_atmos_tower_t4",
    "refinery_vacuum_tower_t4",
    "refinery_cracker_t4",
    "refinery_reformer_t4",
    "refinery_polymerizer_t4",
];

/// 内部 11×3×7 共 231 格，要 1 台排风扇。
fn build(hall: &mut Hall) {
    hall.shell(BlockPos::new(13, 5, 9), &["plant_siding", "plant_truss"]);
    hall.put(CRUDE, "port_fluid_in_t4");
    hall.put(CATALYST, "port_item_in");
    hall.put(PLASTIC, "port_item_out");
    for tank in TANKS {
        hall.put(tank, "port_fluid_out_t2");
    }
    hall.put(BlockPos::new(13, 2, 2), "port_energy_t4");
    hall.put(BlockPos::new(14, 2, 2), "cable_t4");
    hall.put(BlockPos::new(15, 2, 2), "creative_source");
    hall.put(TERMINAL, "plant_terminal_refinery");
    for (x, device) in (3..).zip(DEVICES) {
        hall.put(BlockPos::new(x, 2, 4), device);
    }
    hall.flush();
}

fn stock(hall: &mut Hall, crude: u32) {
    let catalyst = hall.item("catalyst");
    let load = |m: &mut Machine| m.input.insert(catalyst, 2);
    assert_eq!(hall.state.industry.with_machine(CATALYST, load), Some(2));
    let fluid = hall.state.industry.shop.fluid_id("crude_oil").unwrap();
    let fill = |m: &mut Machine| m.tanks_in[0].write().unwrap().fill(fluid, crude);
    assert_eq!(
        hall.state.industry.with_machine(CRUDE, fill),
        Some(Ok(crude))
    );
}

/// 三个流体出料口里某种流体的总量。
fn fluids(hall: &Hall, key: &str) -> u32 {
    let id = hall.state.industry.shop.fluid_id(key).unwrap();
    let read = |m: &Machine| {
        let tank = m.tanks_out[0].read().unwrap();
        tank.contents().filter(|c| c.0 == id).map_or(0, |c| c.1)
    };
    let each = TANKS.map(|at| hall.state.industry.read_machine(at, read).unwrap());
    each.into_iter().sum()
}

/// 4000 毫升原油：常压 4 批得轻气 400、石脑油 1200、轻油 1000、残油 1400；
/// 减压 4 批得重油 1000、沥青 400；重整 2 批得燃料油 1000、氢 200；
/// 裂解 2 批吃掉重油 1000 和氢 200，得轻油 1200。轻气不够一釜（1000），厂里先攒着。
/// 再进 6000 毫升，轻气累计 1000，聚合 1 釜出塑料粉和塑料板各 5 件，用掉 1 份催化剂。
#[test]
fn crude_becomes_fuels_bitumen_and_plastic() {
    let mut hall = Hall::open(None);
    build(&mut hall);
    hall.run(100);
    stock(&mut hall, 4000);
    hall.run(20_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!((view.busy, view.stall), (0, Some(Stall::Conditions)));

    hall.put(BlockPos::new(5, 5, 5), "plant_exhaust");
    hall.run(150_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!((view.devices, view.busy), (5, 0), "{view:?}");
    assert_eq!(fluids(&hall, "light_oil"), 1000 + 1200, "{view:?}");
    assert_eq!(fluids(&hall, "fuel_oil"), 1000);
    assert_eq!(fluids(&hall, "bitumen"), 400);
    assert_eq!(hall.output(PLASTIC, "plate_plastic"), 0);

    let fluid = hall.state.industry.shop.fluid_id("crude_oil").unwrap();
    let fill = |m: &mut Machine| m.tanks_in[0].write().unwrap().fill(fluid, 6000);
    assert_eq!(
        hall.state.industry.with_machine(CRUDE, fill),
        Some(Ok(6000))
    );
    hall.run(200_000);
    let made = |key: &str| hall.output(PLASTIC, key);
    assert_eq!((made("plate_plastic"), made("powder_plastic")), (5, 5));
}

/// 不给催化剂时轻气越攒越多；装上火炬后，攒够 2000 毫升就烧掉。
#[test]
fn flare_burns_spare_gas() {
    let mut hall = Hall::open(None);
    build(&mut hall);
    hall.put(BlockPos::new(5, 5, 5), "plant_exhaust");
    hall.put(BlockPos::new(8, 2, 4), "refinery_flare_t4");
    hall.flush();
    hall.run(100);
    let fluid = hall.state.industry.shop.fluid_id("crude_oil").unwrap();
    let fill = |m: &mut Machine| m.tanks_in[0].write().unwrap().fill(fluid, 8000);
    assert_eq!(
        hall.state.industry.with_machine(CRUDE, fill),
        Some(Ok(8000))
    );
    hall.run(300_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!((view.devices, view.busy), (6, 0), "{view:?}");
    assert_eq!(fluids(&hall, "light_gas"), 0, "{view:?}");
}

/// 只装常压塔和几台支线设备，料口放 `goods`，进 4000 毫升原油（石脑油 1200）后跑完。
fn branch(devices: &[&str], goods: &str) -> Hall {
    let mut hall = Hall::open(None);
    build(&mut hall);
    hall.put(BlockPos::new(5, 5, 5), "plant_exhaust");
    for x in 3..8 {
        hall.put(BlockPos::new(x, 2, 4), "air");
    }
    let names = ["refinery_atmos_tower_t4"].iter().chain(devices);
    for (x, device) in (3..).zip(names) {
        hall.put(BlockPos::new(x, 2, 4), device);
    }
    hall.flush();
    hall.run(100);
    let item = hall.item(goods);
    let load = |m: &mut Machine| m.input.insert(item, 10);
    assert_eq!(hall.state.industry.with_machine(CATALYST, load), Some(10));
    let fluid = hall.state.industry.shop.fluid_id("crude_oil").unwrap();
    let fill = |m: &mut Machine| m.tanks_in[0].write().unwrap().fill(fluid, 4000);
    assert_eq!(
        hall.state.industry.with_machine(CRUDE, fill),
        Some(Ok(4000))
    );
    hall.run(200_000);
    hall
}

/// 石脑油 1200 毫升够橡胶反应釜做 3 批，每批 4 块橡胶板。
#[test]
fn naphtha_and_sulfur_become_rubber() {
    let hall = branch(&["refinery_rubber_reactor_t4"], "powder_sulfur");
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!(hall.output(PLASTIC, "plate_rubber"), 12, "{view:?}");
}

/// 同样的石脑油抽出 3 批共 900 毫升溶剂，调漆机配石英粉做 3 批共 24 份白色涂料。
#[test]
fn solvent_becomes_white_paint_inside_the_hall() {
    let devices = ["refinery_extractor_t4", "refinery_paint_mixer_t4"];
    let hall = branch(&devices, "powder_quartz");
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!(hall.output(PLASTIC, "paint_white"), 24, "{view:?}");
    assert_eq!(fluids(&hall, "solvent"), 0);
}

/// 抽油机立在油田上就能出原油，这是炼化厂原料的来源。
#[test]
fn pump_rig_draws_crude_on_an_oil_field() {
    let field = mw_mod_fluidfield::Wells::new(1, Default::default());
    let columns = (-3000..3000).step_by(48).map(|x| BlockPos::new(x, 2, 0));
    let mut oil = columns.filter(|&p| field.field_at(p).is_some_and(|f| f.fluid == "crude_oil"));
    let at = oil.next().expect("种子 1 下有油田");
    let mut hall = Hall::open(None);
    let chunk = mw_world::ChunkPos::new(at.x.div_euclid(16), 0, 0);
    hall.world
        .insert_chunk(chunk, mw_world::Chunk::filled(mw_world::AIR));
    hall.put(at, "pump_rig_t1");
    let generator = BlockPos::new(at.x, 2, 2);
    hall.put(BlockPos::new(at.x, 2, 1), "cable");
    hall.put(generator, "generator");
    hall.run(100);
    assert!(hall.state.industry.add_fuel(generator, "coal", 8) > 0);
    hall.run(20_000);
    let tank = |m: &Machine| {
        m.tanks_out[0]
            .read()
            .unwrap()
            .contents()
            .map(|c| (c.0, c.1))
    };
    let held = hall.state.industry.read_machine(at, tank).unwrap();
    let crude = hall.state.industry.shop.fluid_id("crude_oil").unwrap();
    assert!(
        held.is_some_and(|(id, ml)| id == crude && ml > 0),
        "{held:?}"
    );
}
