//! 命令作用在哪个区块、要不要写权限。

use super::command::AuthorityCommand;
use mw_world::ChunkPos;

pub(super) fn chunk_of_block(pos: &[i32; 3]) -> ChunkPos {
    let [x, y, z] = pos.map(|c| c.div_euclid(mw_world::CHUNK_SIZE));
    ChunkPos::new(x, y, z)
}

impl AuthorityCommand {
    /// 作用在载具里的箱子或机器。它记在世界不会载入的远处坐标，没有区块可取，也不按区块核对权限。
    pub fn in_craft(&self) -> bool {
        let (Self::Container { pos: [x, y, z], .. } | Self::Factory { pos: [x, y, z], .. }) = *self
        else {
            return false;
        };
        mw_fleet::pocketed(mw_world::BlockPos::new(x, y, z)).is_some()
    }

    /// 返回该命令作用的目标区块坐标，供服务端鉴权校验。
    pub fn chunk_pos(&self) -> ChunkPos {
        match self {
            // 背包与拾取在命令里没有坐标：拾取的区块由服务端按掉落位置判定。
            Self::Inv { .. }
            | Self::Pickup { .. }
            | Self::Eat { .. }
            | Self::Attack { .. }
            | Self::Boat { .. }
            | Self::Village { .. }
            | Self::Vehicle { .. }
            | Self::Deck(_)
            | Self::FeedHound { .. }
            | Self::TendAnimal { .. }
            | Self::Craft { .. }
            | Self::GridClear
            | Self::Throw { .. }
            | Self::Palette { .. }
            | Self::Respawn
            | Self::Intent { .. } => ChunkPos::new(0, 0, 0),
            Self::Area { corners, .. } => {
                corners.map_or(ChunkPos::new(0, 0, 0), |c| chunk_of_block(&c[0]))
            }
            Self::Door { lower: pos, .. } | Self::Sleep { bed: pos } | Self::Interact { pos } => {
                chunk_of_block(pos)
            }
            Self::PlaceBlock { pos, .. }
            | Self::Break { pos, .. }
            | Self::Use { pos, .. }
            | Self::Factory { pos, .. }
            | Self::Vault { pos, .. }
            | Self::Chip { pos, .. }
            | Self::Container { pos, .. }
            | Self::Crew { post: pos, .. } => chunk_of_block(pos),
            Self::Enchant(cmd) => chunk_of_block(&cmd.station_pos()),
        }
    }

    /// 回执里的目标区块是否与本命令相符。拾取的区块只有服务端知道，客户端不核对。
    pub fn receipt_target_ok(&self, chunk: ChunkPos) -> bool {
        matches!(
            self,
            Self::Pickup { .. }
                | Self::Attack { .. }
                | Self::TendAnimal { .. }
                | Self::Boat { .. }
                | Self::Vehicle { .. }
                | Self::Deck(_)
                | Self::Village { .. }
        ) || chunk == self.chunk_pos()
    }

    /// 需要区块写权限的目标区块；只改自己背包的命令没有。
    pub fn grant_chunk(&self) -> Option<ChunkPos> {
        match self {
            // 载具上的箱子由执行时按载具所在的区块核对。
            _ if self.in_craft() => None,
            // 手持同频入口既不读写目标格，也不要求订阅远端箱区块。实体箱命令仍核对区块。
            Self::Factory {
                pos, kind, item, ..
            } if *pos == mw_mod_factory::frequency::HAND
                && *kind == mw_mod_factory::Kind::Configure.code()
                && mw_mod_factory::frequency::Command::parse(item).is_some() =>
            {
                None
            }
            Self::Inv { .. }
            | Self::Pickup { .. }
            | Self::Eat { .. }
            | Self::Attack { .. }
            | Self::Boat { .. }
            | Self::Village { .. }
            | Self::Vehicle { .. }
            | Self::Deck(_)
            | Self::FeedHound { .. }
            | Self::TendAnimal { .. }
            | Self::Craft { .. }
            | Self::GridClear
            | Self::Throw { .. }
            | Self::Palette { .. }
            | Self::Respawn
            | Self::Area { .. }
            | Self::Intent { .. } => None,
            Self::Door { .. }
            | Self::Sleep { .. }
            | Self::Interact { .. }
            | Self::PlaceBlock { .. }
            | Self::Break { .. }
            | Self::Use { .. }
            | Self::Factory { .. }
            | Self::Vault { .. }
            | Self::Chip { .. }
            | Self::Container { .. }
            | Self::Crew { .. }
            | Self::Enchant(_) => Some(self.chunk_pos()),
        }
    }

    pub(super) fn to_runtime_payload(&self) -> Vec<u8> {
        match self {
            Self::PlaceBlock { pos, block } => {
                format!("place {} {} {} {block}", pos[0], pos[1], pos[2]).into_bytes()
            }
            // 其余命令不经文本载荷，由宿主按各域暂存差量提交。
            _ => Vec::new(),
        }
    }
}
