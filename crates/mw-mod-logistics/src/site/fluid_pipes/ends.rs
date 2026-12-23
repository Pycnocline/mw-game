//! 储罐端点和当前接入的设备。

use super::*;
use mw_world::BlockAccess;

/// 一端的身份和储罐句柄。机器取第一个输出罐当源、第一个输入罐当目标。
pub(super) fn open_end(
    factory: &Factory,
    tanks: &mut super::super::tanks::Tanks,
    world: &World,
    pos: BlockPos,
    source: bool,
) -> Option<(End, Shared<Tank>)> {
    if let Some(id) = factory.machines.machine_at(pos) {
        return Some((End::Machine(id), factory.machine_tank(id, source, 0)?));
    }
    let tank = tanks.tank_at(world, pos)?;
    let identity = Arc::as_ptr(&tank) as *const () as usize;
    Some((End::Tank(pos, identity), tank))
}

/// 为读档停放的流体管打开端点：已载入方块走常规路径；未载入时只认已驻留的机器或已还原的储罐。
pub(super) fn open_parked_end(
    factory: &Factory,
    tanks: &mut super::super::tanks::Tanks,
    world: &World,
    pos: BlockPos,
    source: bool,
) -> Option<(End, Shared<Tank>)> {
    if let Some(id) = factory.machines.machine_at(pos) {
        return Some((End::Machine(id), factory.machine_tank(id, source, 0)?));
    }
    let tank = if world.block(pos).is_some() {
        tanks.tank_at(world, pos)?
    } else {
        tanks.all().get(&pos)?.clone()
    };
    let identity = Arc::as_ptr(&tank) as *const () as usize;
    Some((End::Tank(pos, identity), tank))
}

/// 原端点的运行对象是否仍存在且身份未变。
pub(super) fn end_alive(
    factory: &Factory,
    tanks: &super::super::tanks::Tanks,
    end: End,
    pos: BlockPos,
) -> bool {
    match end {
        End::Machine(id) => factory.machines.machine_at(pos) == Some(id),
        End::Tank(p, id) => {
            p == pos
                && tanks
                    .all()
                    .get(&p)
                    .is_some_and(|t| Arc::as_ptr(t) as *const () as usize == id)
        }
    }
}

pub(super) fn link_for(run: &Run, tanks: &super::super::tanks::Tanks) -> FluidLink {
    let metal = |t: u8| Material {
        class: Class::Metal,
        tier: u32::from(t),
    };
    let segs: Vec<FluidSegment> = run
        .chain
        .tiers
        .iter()
        .map(|&t| {
            TierRules
                .fluid_segment(metal(t), Size::Standard)
                .unwrap_or(FluidSegment::tier(0))
        })
        .collect();
    let mut line = FluidLine::new(segs);
    let chain = &run.chain;
    line.bind_ports(
        tanks.ports.connect(chain.source, chain.cells[0]),
        tanks
            .ports
            .connect(chain.target, *chain.cells.last().expect("非空流体管")),
    );
    line.rating = run
        .chain
        .tiers
        .iter()
        .map(|&t| TierRules.heat_rating(metal(t)))
        .min()
        .unwrap_or(line.rating);
    FluidLink {
        line,
        src: run.tanks.0.clone(),
        dst: run.tanks.1.clone(),
    }
}
