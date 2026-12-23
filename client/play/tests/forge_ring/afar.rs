//! 从加载范围外看熔星炉。
use super::{wait, AT};
use glam::Vec3;
use mw_play::VoxelGame;
use std::path::Path;

/// 抄一份存档目录。
pub fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().map(Result::unwrap) {
        let to = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &to);
        } else {
            std::fs::copy(entry.path(), to).unwrap();
        }
    }
}

/// 走出加载范围，环、斜环和静止的炉体都还画着，换成粗网格；雾满以后一起不画；走回来让给真方块。
pub fn whole(game: &mut VoxelGame) {
    const SIGHT: f32 = 1900.0;
    let home = game.player().body.pos;
    let away = |x: f32| Vec3::new(AT.x as f32 + x, AT.y as f32 + 1.0, AT.z as f32);
    game.teleport(away(700.0));
    wait(game, "控制器卸载", |g| g.block(AT).is_none());
    let mut parts = std::collections::BTreeMap::new();
    let mut draw = |g: &mut VoxelGame, eye: Vec3| {
        let draws = g.space_draws(eye, SIGHT);
        for id in draws.gone {
            parts.remove(&id.0);
        }
        for f in draws.frames {
            let (hidden, meshes) = parts.entry(f.id.0).or_insert((false, Default::default()));
            *hidden = f.hidden;
            let meshes: &mut std::collections::BTreeMap<_, usize> = meshes;
            meshes.retain(|k, _| !f.removed.contains(k));
            let faces = |m: &mw_scene::voxel::ChunkMesh| m.opaque.indices.len() / 6;
            meshes.extend(
                f.meshes
                    .iter()
                    .map(|m| (m.key.map(|v| i32::try_from(v).unwrap()), faces(m))),
            );
        }
        let of = |p: &(bool, std::collections::BTreeMap<_, usize>)| (p.0, p.1.values().sum());
        parts.values().map(of).collect::<Vec<(bool, usize)>>()
    };
    let mut seen = Vec::new();
    wait(game, "远处的一整座", |g| {
        seen = draw(g, away(700.0));
        // 外环、两道斜环、静止的部分。
        seen.len() == 4 && seen.iter().all(|&(hidden, faces)| !hidden && faces > 50)
    });
    assert!(game.giant_reach(away(700.0)) > 700.0);
    let foggy = draw(game, away(2200.0));
    assert!(foggy.iter().all(|&(hidden, _)| hidden), "{foggy:?}");
    game.teleport(home);
    wait(game, "走近后静止的部分让给真方块", |g| {
        let eye = g.player().body.pos.as_vec3();
        g.block(AT).is_some() && draw(g, eye).iter().filter(|p| !p.0).count() == 3
    });
}
