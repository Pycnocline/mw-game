//! 炼油化工厂端到端：原油和催化剂进厂，残油、重油、石脑油、氢都留在厂里接着用，
//! 出来的是轻油、燃料油、沥青和塑料板。

mod hall_kit;

use hall_kit::Hall;
use mw_machine::Machine;
use mw_mod_plant::{Module, Stall};
use mw_world::BlockPos;

const TERMINAL: BlockPos = BlockPos::new(40, 2, 2);
const CRUDE: BlockPos = BlockPos::new(1, 2, 3);
const CATALYST: BlockPos = BlockPos::new(1, 2, 5);
const PLASTIC: BlockPos = BlockPos::new(45, 2, 3);
/// 三种液体产物各一个出料口。
const TANKS: [BlockPos; 3] = [
    BlockPos::new(45, 2, 5),
    BlockPos::new(45, 2, 7),
    BlockPos::new(45, 2, 9),
];
/// 要加热的塔和炉旁边摆的一套配套。
macro_rules! heated {
    ($block:literal) => {
        concat!(
            $block,
            "+plant_control+plant_power+plant_furnace+plant_cooler+plant_pump"
        )
    };
}
/// 五台主装置各带自己的配套；重整不另配加热炉，聚合釜多一座上下料台。
const DEVICES: [&str; 5] = [
    heated!("refinery_atmos_tower_t4"),
    heated!("refinery_vacuum_tower_t4"),
    heated!("refinery_cracker_t4"),
    "refinery_reformer_t4+plant_control+plant_power+plant_cooler+plant_pump",
    "refinery_polymerizer_t4+plant_control+plant_power+plant_cooler+plant_pump+plant_loader",
];
const FLARE: &str = "refinery_flare_t4+plant_control+plant_pump";
const RUBBER: &str = "refinery_rubber_reactor_t4+plant_control+plant_power+plant_pump+plant_loader";
const EXTRACTOR: &str = "refinery_extractor_t4+plant_control+plant_power+plant_cooler+plant_pump";
const PAINT: &str = "refinery_paint_mixer_t4+plant_control+plant_power+plant_pump+plant_loader";

/// 排好设备，按占到的大小围厂房；返回屋顶高度。排风扇另装。
fn build(hall: &mut Hall, devices: &[&str]) -> i32 {
    let far = hall.line_up(devices);
    let far = BlockPos::new(45, far.y + 2, far.z + 2);
    hall.shell(far, &["plant_siding", "plant_truss"]);
    hall.put(CRUDE, "port_fluid_in_t4");
    hall.put(CATALYST, "port_item_in");
    hall.put(PLASTIC, "port_item_out");
    for tank in TANKS {
        hall.put(tank, "port_fluid_out_t2");
    }
    hall.put(BlockPos::new(45, 2, 4), "port_energy_t5");
    hall.put(BlockPos::new(46, 2, 4), "cable_t5");
    hall.put(BlockPos::new(47, 2, 4), "creative_source");
    hall.put(TERMINAL, "plant_terminal_refinery");
    hall.flush();
    far.y
}

/// 屋顶上一排排风扇，够这么大的厂房换气。
fn fans(hall: &mut Hall, roof: i32) {
    for x in (4..44).step_by(4) {
        hall.put(BlockPos::new(x, roof, 5), "plant_exhaust");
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
    let roof = build(&mut hall, &DEVICES);
    hall.run(2000);
    stock(&mut hall, 4000);
    hall.run(20_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!((view.busy, view.stall), (0, Some(Stall::Conditions)));

    fans(&mut hall, roof);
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

/// 常压塔旁边缺一样配套就不开工，窗口写明缺哪样；补上才走料。
#[test]
fn a_tower_waits_for_its_pumps() {
    let mut hall = Hall::open(None);
    let line = "refinery_atmos_tower_t4+plant_control+plant_power+plant_furnace+plant_cooler";
    let roof = build(&mut hall, &[line]);
    fans(&mut hall, roof);
    hall.run(2000);
    stock(&mut hall, 1000);
    hall.run(30_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!(view.stall, Some(Stall::Module(Module::Pump)), "{view:?}");
    assert_eq!(fluids(&hall, "light_oil"), 0);
    // 冷凝器占到 x=20，泵组贴着它东面放。
    hall.put(BlockPos::new(22, 2, 3), "plant_pump");
    hall.run(30_000);
    assert_eq!(fluids(&hall, "light_oil"), 250);
}

/// 不给催化剂时轻气越攒越多；装上火炬后，攒够 2000 毫升就烧掉。
#[test]
fn flare_burns_spare_gas() {
    let mut hall = Hall::open(None);
    let roof = build(&mut hall, &[&DEVICES[..], &[FLARE]].concat());
    fans(&mut hall, roof);
    hall.run(2000);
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
    let names = [&DEVICES[..1], devices].concat();
    let roof = build(&mut hall, &names);
    fans(&mut hall, roof);
    hall.run(2000);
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
    let hall = branch(&[RUBBER], "powder_sulfur");
    let view = hall.state.plant_view(TERMINAL).unwrap();
    assert_eq!(hall.output(PLASTIC, "plate_rubber"), 12, "{view:?}");
}

/// 同样的石脑油抽出 3 批共 900 毫升溶剂，调漆机配石英粉做 3 批共 24 份白色涂料。
#[test]
fn solvent_becomes_white_paint_inside_the_hall() {
    let hall = branch(&[EXTRACTOR, PAINT], "powder_quartz");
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
    hall.run(2000);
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
