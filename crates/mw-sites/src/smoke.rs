//! S1 骨架验证用的各层级最小烟测原型几何。

use crate::ir::{FixtureKind, Piece, Rot4};
use crate::palette::MatToken;
use crate::plan::Tier;

/// 为 S1 骨架生成每个层级的最小烟测原型原语列表。
pub fn smoke_pieces(tier: Tier) -> Vec<Piece> {
    match tier {
        Tier::Wonder => vec![
            Piece::Cuboid {
                min: [-6, -2, -6],
                max: [6, 0, 6],
                token: MatToken::Floor,
                flags: 0,
            },
            Piece::HollowBox {
                min: [-5, 1, -5],
                max: [5, 7, 5],
                wall: MatToken::WallPrimary,
                air: true,
            },
            Piece::Cuboid {
                min: [-5, 8, -5],
                max: [5, 8, 5],
                token: MatToken::Roof,
                flags: 0,
            },
            Piece::Fixture {
                pos: [0, 1, 0],
                rot: Rot4::R0,
                kind: FixtureKind::SealedArchive,
                tag: 0,
            },
            Piece::Fixture {
                pos: [0, 5, 0],
                rot: Rot4::R0,
                kind: FixtureKind::Lantern,
                tag: 0,
            },
        ],
        Tier::Village => vec![
            Piece::Cuboid {
                min: [-4, -1, -4],
                max: [4, 0, 4],
                token: MatToken::Floor,
                flags: 0,
            },
            Piece::HollowBox {
                min: [-3, 1, -3],
                max: [3, 4, 3],
                wall: MatToken::WallPrimary,
                air: true,
            },
            Piece::Cuboid {
                min: [-3, 5, -3],
                max: [3, 5, 3],
                token: MatToken::Roof,
                flags: 0,
            },
            Piece::Fixture {
                pos: [0, 1, 0],
                rot: Rot4::R0,
                kind: FixtureKind::Bell,
                tag: 0,
            },
            Piece::Fixture {
                pos: [1, 1, 0],
                rot: Rot4::R0,
                kind: FixtureKind::Workbench,
                tag: 0,
            },
        ],
        Tier::Tower => vec![
            Piece::Cuboid {
                min: [-3, -1, -3],
                max: [3, 0, 3],
                token: MatToken::WallAccent,
                flags: 0,
            },
            Piece::HollowBox {
                min: [-2, 1, -2],
                max: [2, 10, 2],
                wall: MatToken::Pillar,
                air: true,
            },
            Piece::Cuboid {
                min: [-3, 11, -3],
                max: [3, 11, 3],
                token: MatToken::Roof,
                flags: 0,
            },
            Piece::Fixture {
                pos: [0, 12, 0],
                rot: Rot4::R0,
                kind: FixtureKind::Lantern,
                tag: 0,
            },
        ],
        Tier::Dungeon => vec![
            Piece::HollowBox {
                min: [-4, -6, -4],
                max: [4, -1, 4],
                wall: MatToken::WallPrimary,
                air: true,
            },
            Piece::Cuboid {
                min: [-1, 0, -1],
                max: [1, 2, 1],
                token: MatToken::WallAccent,
                flags: 0,
            },
            Piece::Fixture {
                pos: [0, -5, 0],
                rot: Rot4::R0,
                kind: FixtureKind::SealedChest,
                tag: 0,
            },
            Piece::Fixture {
                pos: [0, -3, 0],
                rot: Rot4::R0,
                kind: FixtureKind::SignalLamp,
                tag: 0,
            },
        ],
        Tier::Outpost => vec![
            Piece::Cuboid {
                min: [-2, -1, -2],
                max: [2, 0, 2],
                token: MatToken::Floor,
                flags: 0,
            },
            Piece::HollowBox {
                min: [-2, 1, -2],
                max: [2, 3, 2],
                wall: MatToken::WallPrimary,
                air: true,
            },
            Piece::Cuboid {
                min: [-2, 4, -2],
                max: [2, 4, 2],
                token: MatToken::Roof,
                flags: 0,
            },
            Piece::Fixture {
                pos: [0, 1, 0],
                rot: Rot4::R0,
                kind: FixtureKind::Campfire,
                tag: 0,
            },
        ],
    }
}
