//! 玩家分片的版本化小端编码。版本 2 追加所在维度，版本 3 追加各维度的上次离开位置，版本 4 追加两套背包的合成格（只在任一格非空时才写，见 `grid_wire`）；更早版本的分片读作主维度、空记录与空合成格。服内物品号、网络身份和权限都不写入。

use crate::{armor_wire, grid_wire, inventory, Mode, PlayerState, Respawn};
use mw_items::{ItemRegistry, PlayerProgress};
use mw_save::{Reader, Writer};
use mw_session::PlayerId;

pub(crate) const MAX_BYTES: usize = 4 * 1024 * 1024;
const MAX_DIET: usize = 64 * 1024;
/// 主维度标识，版本 1 的分片没有维度字段时读作它。
pub(crate) const MAIN_DIMENSION: &str = "base:overworld";
const MAX_DIM_NAME: usize = 128;
/// 记住位置的维度数上限。
pub(crate) const MAX_AT: usize = 64;

fn validate(state: &PlayerState) -> Result<(), String> {
    let valid = |pos: [f64; 3]| {
        pos.into_iter()
            .all(|v| (i32::MIN as f64..=i32::MAX as f64).contains(&v))
    };
    if !valid(state.position)
        || !state.yaw.is_finite()
        || !state.pitch.is_finite()
        || state.pitch.abs() > std::f32::consts::FRAC_PI_2
        || state.respawn.as_ref().is_some_and(|r| !valid(r.position))
    {
        return Err("玩家位姿或重生点无效".into());
    }
    if state.diet.len() > MAX_DIET {
        return Err("玩家饮食记录超限".into());
    }
    if state.dimension.is_empty()
        || state.dimension.len() > MAX_DIM_NAME
        || state.dimension.chars().any(char::is_control)
    {
        return Err("玩家所在维度标识无效".into());
    }
    let sorted = state.at.windows(2).all(|w| w[0].0 < w[1].0);
    if state.at.len() > MAX_AT
        || !sorted
        || state.at.iter().any(|(name, pos)| {
            name.is_empty()
                || name.len() > MAX_DIM_NAME
                || name.chars().any(char::is_control)
                || !valid(*pos)
        })
    {
        return Err("玩家各维度的上次位置无效".into());
    }
    Ok(())
}

fn write_pos(w: &mut Writer, pos: [f64; 3]) {
    for v in pos {
        w.u64(v.to_bits());
    }
}

fn read_pos(r: &mut Reader<'_>) -> Result<[f64; 3], String> {
    Ok([r.u64()?, r.u64()?, r.u64()?].map(f64::from_bits))
}

pub(crate) fn encode(
    reg: &ItemRegistry,
    generation: u64,
    state: &PlayerState,
) -> Result<Vec<u8>, String> {
    validate(state)?;
    let version = if !state.progress.is_default() {
        6
    } else if !armor_wire::both_empty(&state.survival, &state.creative) {
        5
    } else if !grid_wire::both_empty(&state.survival, &state.creative) {
        4
    } else {
        3
    };
    let mut out = Writer::new();
    out.str("MWPL")
        .u32(version)
        .u64(generation)
        .u64(state.player.0)
        .u64(state.revision);
    write_pos(&mut out, state.position);
    out.u32(state.yaw.to_bits()).u32(state.pitch.to_bits());
    if let Some(respawn) = &state.respawn {
        out.u8(if respawn.bed.is_some() { 2 } else { 1 });
        write_pos(&mut out, respawn.position);
        if let Some([x, y, z]) = respawn.bed {
            out.i32(x).i32(y).i32(z);
        }
    } else {
        out.u8(0);
    }
    out.u32(state.health).u32(state.air_ms).bytes(&state.diet);
    out.u8(match state.mode {
        Mode::Survival => 0,
        Mode::Creative => 1,
    });
    // 先逐项约束可变长物品数据，再对含固定槽位头的整份快照计费。
    let mut remaining = MAX_BYTES;
    inventory::write(&mut out, reg, &state.survival, &mut remaining)?;
    inventory::write(&mut out, reg, &state.creative, &mut remaining)?;
    out.str(&state.dimension);
    out.u32(state.at.len() as u32);
    for (name, pos) in &state.at {
        out.str(name);
        write_pos(&mut out, *pos);
    }
    if version >= 4 {
        grid_wire::write(&mut out, reg, &state.survival, &mut remaining)?;
        grid_wire::write(&mut out, reg, &state.creative, &mut remaining)?;
    }
    if version >= 5 {
        armor_wire::write(&mut out, reg, &state.survival, &mut remaining)?;
        armor_wire::write(&mut out, reg, &state.creative, &mut remaining)?;
    }
    if version >= 6 {
        let p = state.progress;
        out.u64(p.xp).u64(p.total_xp_earned).u64(p.ench_nonce);
    }
    let bytes = out.finish();
    if bytes.len() > MAX_BYTES {
        return Err("玩家分片过大".into());
    }
    Ok(bytes)
}

pub(crate) fn decode(
    reg: &ItemRegistry,
    generation: u64,
    bytes: &[u8],
) -> Result<PlayerState, String> {
    let mut r = Reader::new(bytes);
    if bytes.len() > MAX_BYTES || r.str()? != "MWPL" {
        return Err("玩家分片长度、格式或世界代不符".into());
    }
    let version = r.u32()?;
    if !matches!(version, 1..=6) || r.u64()? != generation {
        return Err("玩家分片长度、格式或世界代不符".into());
    }
    let player = PlayerId(r.u64()?);
    let revision = r.u64()?;
    let position = read_pos(&mut r)?;
    let yaw = f32::from_bits(r.u32()?);
    let pitch = f32::from_bits(r.u32()?);
    let respawn = match r.u8()? {
        0 => None,
        tag @ (1 | 2) => Some(Respawn {
            position: read_pos(&mut r)?,
            bed: if tag == 2 {
                Some([r.i32()?, r.i32()?, r.i32()?])
            } else {
                None
            },
        }),
        _ => return Err("玩家重生点类型无效".into()),
    };
    let health = r.u32()?;
    let air_ms = r.u32()?;
    let diet = r.bytes()?;
    if diet.len() > MAX_DIET {
        return Err("玩家饮食记录超限".into());
    }
    let state = PlayerState {
        player,
        revision,
        position,
        yaw,
        pitch,
        respawn,
        health,
        air_ms,
        diet: diet.to_owned(),
        mode: match r.u8()? {
            0 => Mode::Survival,
            1 => Mode::Creative,
            _ => return Err("玩家模式无效".into()),
        },
        survival: inventory::read(&mut r, reg)?,
        creative: inventory::read(&mut r, reg)?,
        dimension: String::new(),
        at: Vec::new(),
        progress: PlayerProgress::default(),
    };
    let mut state = state;
    state.dimension = if version >= 2 {
        r.str()?.to_owned()
    } else {
        MAIN_DIMENSION.to_owned()
    };
    if version >= 3 {
        let n = r.u32()? as usize;
        if n > MAX_AT {
            return Err("玩家各维度的上次位置超限".into());
        }
        for _ in 0..n {
            let name = r.str()?.to_owned();
            state.at.push((name, read_pos(&mut r)?));
        }
    }
    if version >= 4 {
        grid_wire::read(&mut r, reg, &mut state.survival)?;
        grid_wire::read(&mut r, reg, &mut state.creative)?;
    }
    if version >= 5 {
        armor_wire::read(&mut r, reg, &mut state.survival)?;
        armor_wire::read(&mut r, reg, &mut state.creative)?;
    }
    if version >= 6 {
        state.progress = PlayerProgress {
            xp: r.u64()?,
            total_xp_earned: r.u64()?,
            ench_nonce: r.u64()?,
        };
    }
    if !r.is_empty() {
        return Err("玩家分片含多余字节".into());
    }
    validate(&state)?;
    Ok(state)
}
