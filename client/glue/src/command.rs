//! 游戏层的命令换成会话命令。

use mw_net::SessionCmd;
use mw_play::RemoteCmd;

/// 游戏层排出的一条联机命令。
pub fn session_cmd(cmd: RemoteCmd) -> SessionCmd {
    match cmd {
        RemoteCmd::Casting { text, pour } => SessionCmd::Intent {
            system: "casting".into(),
            verb: if pour { "pour" } else { "set" }.into(),
            arg: text,
        },
        RemoteCmd::Pickup { drop_id } => SessionCmd::Pickup { drop_id },
        RemoteCmd::Attack { actor_id } => SessionCmd::Attack { actor_id },
        RemoteCmd::Boat { op, id, pos_mm } => SessionCmd::Boat { op, id, pos_mm },
        RemoteCmd::Vehicle { op, id, pos } => SessionCmd::Vehicle { op, id, pos },
        RemoteCmd::Deck(edit) => SessionCmd::Deck(edit),
        RemoteCmd::Crew { post, order } => SessionCmd::Crew { post, order },
        RemoteCmd::Village {
            op,
            id,
            pos_mm,
            offer,
        } => SessionCmd::Village {
            op,
            id,
            pos_mm,
            offer,
        },
        RemoteCmd::FeedHound { actor_id } => SessionCmd::FeedHound { actor_id },
        RemoteCmd::TendAnimal { actor_id } => SessionCmd::TendAnimal { actor_id },
        RemoteCmd::Inv {
            kind,
            slot,
            slot2,
            button,
        } => SessionCmd::Inv {
            kind,
            slot,
            slot2,
            button,
            expect_rev: 0,
        },
        RemoteCmd::Craft { dim, mode } => SessionCmd::Craft { dim, mode },
        RemoteCmd::Throw { from, count, aim } => SessionCmd::Throw { from, count, aim },
        RemoteCmd::Palette { item, button } => SessionCmd::Palette { item, button },
        RemoteCmd::Container {
            pos,
            kind,
            slot,
            count,
        } => SessionCmd::Container {
            pos,
            kind,
            slot,
            count,
            expect_rev: 0,
        },
        // 只使用原格；与放置共用线上的主手命令，命中面不参与名单与工具判定。
        RemoteCmd::VacuumCard { pos }
        | RemoteCmd::ToolUse { pos }
        | RemoteCmd::FarmSweep { pos } => SessionCmd::UseBlock {
            pos,
            face: 2,
            look: mw_world::LOOK_NONE,
        },
        RemoteCmd::CutFace { pos, face } => SessionCmd::Vault {
            pos,
            op: mw_net::VaultOp::CutFace { face },
        },
        RemoteCmd::Bucket { pos, face } => SessionCmd::UseBlock {
            pos,
            face,
            look: mw_world::LOOK_NONE,
        },
        RemoteCmd::Eat { slot } => SessionCmd::Eat { slot },
        RemoteCmd::Door { lower } => SessionCmd::Door { lower },
        RemoteCmd::Interact { pos } => SessionCmd::Interact { pos },
        RemoteCmd::Area(corners, sneak) => SessionCmd::Area(corners, sneak),
        RemoteCmd::Chip { pos, from } => SessionCmd::Chip { pos, from },
        RemoteCmd::Sleep { bed } => SessionCmd::Sleep { bed },
        RemoteCmd::Respawn => SessionCmd::Respawn,
        RemoteCmd::Intent { system, verb, arg } => SessionCmd::Intent { system, verb, arg },
    }
}
