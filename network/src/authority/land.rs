//! 进服回复里的远景种子：客户端据此用同一套生成规则算出远处地表，不向服务端要区块。
//!
//! 只有主世界钉选默认或超平坦预设时给得出来。种子能推算矿和遗迹的位置，开服可以关掉
//! （[`super::AuthorityGrants::set_share_seed`]）。

use anyhow::{bail, ensure, Result};
use mw_worldgen::versioning::{read_pin, DEFAULT_PRESET};
use std::path::Path;

/// 一个世界的远景取样参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FarLand {
    /// 世界种子。
    pub seed: i64,
    /// 生成器版本。
    pub version: u32,
    /// 超平坦预设。
    pub flat: bool,
}

impl FarLand {
    /// 一个标记字节；有内容时再跟种子 8 字节、版本 4 字节、超平坦 1 字节。
    pub(super) fn encode(land: Option<Self>, out: &mut Vec<u8>) {
        let Some(land) = land else {
            return out.push(0);
        };
        out.push(1);
        out.extend(land.seed.to_le_bytes());
        out.extend(land.version.to_le_bytes());
        out.push(u8::from(land.flat));
    }

    /// 读出一份，返回它和剩下的字节。
    pub(super) fn decode(bytes: &[u8]) -> Result<(Option<Self>, &[u8])> {
        match bytes.split_first() {
            Some((0, rest)) => Ok((None, rest)),
            Some((1, rest)) => {
                ensure!(rest.len() >= 13, "truncated far land");
                let (body, rest) = rest.split_at(13);
                let land = Self {
                    seed: i64::from_le_bytes(body[..8].try_into()?),
                    version: u32::from_le_bytes(body[8..12].try_into()?),
                    flat: body[12] != 0,
                };
                Ok((Some(land), rest))
            }
            _ => bail!("invalid far land"),
        }
    }
}

/// 从存档读出；读不出或这个预设没有远景时为 `None`，联机照常进行。
pub(super) fn read(dir: &Path) -> Option<FarLand> {
    let meta = mw_save::read_world_meta(dir).ok()?;
    let pin = read_pin(&meta.records).ok()?;
    let flat = pin.preset == mw_worldgen::FLAT_PRESET;
    let usual = (flat || pin.preset == DEFAULT_PRESET) && matches!(pin.version, 1 | 2);
    usual.then_some(FarLand {
        seed: meta.seed,
        version: pin.version,
        flat,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn far_land_round_trips_and_leaves_the_rest_alone() {
        let land = FarLand {
            seed: -7,
            version: 2,
            flat: true,
        };
        for case in [None, Some(land)] {
            let mut bytes = Vec::new();
            FarLand::encode(case, &mut bytes);
            bytes.push(9);
            assert_eq!(FarLand::decode(&bytes).unwrap(), (case, [9].as_slice()));
        }
        assert!(FarLand::decode(&[1, 0, 0]).is_err());
        assert!(FarLand::decode(&[2]).is_err());
    }
}
