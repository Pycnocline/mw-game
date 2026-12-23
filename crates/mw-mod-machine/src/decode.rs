//! 加工机器、熔炉与冷却架状态的严格二进制解码。

use crate::encode::{SavedFurnace, SavedMachine, SavedRack};
use mw_machine::{
    Batch, CoolingRackState, FluidIo, FurnaceRecipe, FurnaceRunState, FurnaceSpec, FurnaceState,
    MachineState, Mode, OrderState, Recipe, SlotState,
};
use mw_power::Port;
use mw_runtime::Reader;
use mw_world::BlockPos;

pub(crate) struct DecodedWorld {
    pub now_ms: u64,
    pub power_supply: u64,
    pub ext_avail: Option<u64>,
    pub ext_granted: Option<u64>,
    pub formed: usize,
    pub tracked: usize,
    pub machines: Vec<SavedMachine>,
    pub furnaces: Vec<SavedFurnace>,
    pub racks: Vec<SavedRack>,
}

pub(crate) fn default_port() -> Port {
    Port {
        node: 7,
        tier: 7,
        width: 255,
        seq: 2,
    }
}

fn read_pos(r: &mut Reader<'_>) -> Result<BlockPos, String> {
    crate::cmd::check_pos(BlockPos::new(
        r.u32()? as i32,
        r.u32()? as i32,
        r.u32()? as i32,
    ))
}

fn read_pairs(r: &mut Reader<'_>) -> Result<Vec<(u32, u32)>, String> {
    let len = r.u32()? as usize;
    let mut out = Vec::with_capacity(len.min(1024));
    for _ in 0..len {
        out.push((r.u32()?, r.u32()?));
    }
    Ok(out)
}

fn read_recipe(r: &mut Reader<'_>) -> Result<Recipe, String> {
    let id = r.u32()?;
    let min_tier = r.u8()?;
    let inputs = read_pairs(r)?;
    let outputs = read_pairs(r)?;
    let mode_len = r.u32()? as usize;
    let mut modes = Vec::with_capacity(mode_len.min(64));
    for _ in 0..mode_len {
        modes.push(Mode {
            duration_ms: r.u64()?,
            power: r.u64()?,
        });
    }
    let recipe = Recipe {
        id,
        min_tier,
        inputs,
        outputs,
        fluids: FluidIo::default(),
        modes,
    };
    if !recipe.is_valid() {
        return Err("无效配方数据".into());
    }
    Ok(recipe)
}

fn read_slots(r: &mut Reader<'_>) -> Result<Vec<SlotState>, String> {
    let len = r.u32()? as usize;
    let mut out = Vec::with_capacity(len.min(4096));
    for _ in 0..len {
        out.push(SlotState {
            item: r.u32()?,
            count: r.u32()?,
            reserved: r.u32()?,
            cap: r.u32()?,
        });
    }
    Ok(out)
}

fn read_machine(r: &mut Reader<'_>) -> Result<SavedMachine, String> {
    let pos = read_pos(r)?;
    let tier = r.u8()?;
    let slots = r.u32()? as usize;
    let cap = r.u32()?;
    if slots == 0 || cap == 0 || tier > 7 {
        return Err("机器参数非法".into());
    }
    let input = read_slots(r)?;
    let output = read_slots(r)?;
    let order = match r.u8()? {
        0 => None,
        1 => {
            let recipe = read_recipe(r)?;
            let remaining = r.u64()?;
            let mode = r.u32()? as usize;
            if mode >= recipe.modes.len() {
                return Err("配方模式越界".into());
            }
            Some(OrderState {
                recipe,
                remaining,
                mode,
            })
        }
        _ => return Err("订单标志非法".into()),
    };
    let b_len = r.u32()? as usize;
    let mut batches = Vec::with_capacity(b_len.min(256));
    for _ in 0..b_len {
        let (seq, recipe_id, min_tier, duration_ms, power, progress_ms) =
            (r.u64()?, r.u32()?, r.u8()?, r.u64()?, r.u64()?, r.u64()?);
        if duration_ms == 0 {
            return Err("运行批次耗时不能为零".into());
        }
        let inputs = read_pairs(r)?;
        let outputs = read_pairs(r)?;
        batches.push(Batch {
            seq,
            recipe_id,
            min_tier,
            mode: Mode { duration_ms, power },
            progress_ms,
            inputs,
            outputs,
            fluid_in: Vec::new(),
            fluid_out: Vec::new(),
        });
    }
    let next_seq = r.u64()?;
    let energy_used = r.u64()?;
    Ok(SavedMachine {
        pos,
        tier,
        slots,
        cap,
        state: MachineState {
            input,
            output,
            order,
            choice: None,
            faces: 0,
            batches,
            next_seq,
            energy_used,
            warm_ms: 0,
            warm_odd: false,
            valve_open: false,
            tanks_in: Vec::new(),
            tanks_out: Vec::new(),
            reserved_out: Vec::new(),
            turn: Default::default(),
        },
    })
}

fn read_furnace(r: &mut Reader<'_>) -> Result<SavedFurnace, String> {
    let pos = read_pos(r)?;
    let spec = FurnaceSpec {
        port: default_port(),
        heat_power: r.u64()?,
        stations: r.u32()? as usize,
        brick_every: r.u64()?,
    };
    let recipe = FurnaceRecipe {
        temp_deg: r.u32()?,
        duration_ms: r.u64()?,
        power: r.u64()?,
    };
    if spec.stations == 0 || recipe.duration_ms == 0 {
        return Err("熔炉参数非法".into());
    }
    let target_md = r.u64()?;
    let temp_md = r.u64()?;
    let left = r.u64()?;
    let bricks = r.u32()?;
    let started = r.u64()?;
    let delivered = r.u64()?;
    let anchor = r.u64()?;
    let held_heat = r.u8()? != 0;
    let held_hold = r.u8()? != 0;
    let energy = r.u64()?;
    let run_len = r.u32()? as usize;
    let mut runs = Vec::with_capacity(run_len.min(256));
    let mut held_runs = Vec::with_capacity(run_len.min(256));
    for _ in 0..run_len {
        let progress_ms = r.u64()?;
        let locked_ms = r.u64()?;
        if locked_ms == 0 {
            return Err("熔炉工位耗时不能为零".into());
        }
        runs.push(FurnaceRunState {
            progress_ms,
            locked_ms,
        });
        held_runs.push(r.u8()? != 0);
    }
    Ok(SavedFurnace {
        pos,
        spec,
        recipe,
        state: FurnaceState {
            target_md,
            temp_md,
            left,
            bricks,
            started,
            delivered,
            runs,
            anchor,
            held_heat,
            held_hold,
            held_runs,
            energy,
        },
    })
}

fn read_rack(r: &mut Reader<'_>) -> Result<SavedRack, String> {
    let pos = read_pos(r)?;
    let slots = r.u32()? as usize;
    let cool_ms = r.u64()?;
    let cooled = r.u32()?;
    let now = r.u64()?;
    if slots == 0 || cool_ms == 0 {
        return Err("冷却架参数非法".into());
    }
    let l_len = r.u32()? as usize;
    if l_len > slots {
        return Err("冷却架占用格数越界".into());
    }
    let mut left = Vec::with_capacity(l_len);
    for _ in 0..l_len {
        left.push(r.u64()?);
    }
    Ok(SavedRack {
        pos,
        slots,
        cool_ms,
        state: CoolingRackState { left, cooled, now },
    })
}

pub(crate) fn decode(bytes: &[u8]) -> Result<DecodedWorld, String> {
    let mut r = Reader::new(bytes);
    let now_ms = r.u64()?;
    let power_supply = r.u64()?;
    let has_ext = r.u8()?;
    let avail = r.u64()?;
    let granted = r.u64()?;
    let (ext_avail, ext_granted) = match has_ext {
        0 => (None, None),
        1 => (Some(avail), Some(granted)),
        _ => return Err("外部供电标志非法".into()),
    };
    let formed = r.u32()? as usize;
    let tracked = r.u32()? as usize;
    let m_len = r.u32()? as usize;
    let mut machines = Vec::with_capacity(m_len.min(1024));
    for _ in 0..m_len {
        machines.push(read_machine(&mut r)?);
    }
    let f_len = r.u32()? as usize;
    let mut furnaces = Vec::with_capacity(f_len.min(1024));
    for _ in 0..f_len {
        furnaces.push(read_furnace(&mut r)?);
    }
    let r_len = r.u32()? as usize;
    let mut racks = Vec::with_capacity(r_len.min(1024));
    for _ in 0..r_len {
        racks.push(read_rack(&mut r)?);
    }
    if !r.is_empty() {
        return Err("加工机器存档存在多余字节".into());
    }
    Ok(DecodedWorld {
        now_ms,
        power_supply,
        ext_avail,
        ext_granted,
        formed,
        tracked,
        machines,
        furnaces,
        racks,
    })
}
