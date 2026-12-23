//! 一座细腿高塔：远处完整，近处让给真方块，太远或拆掉就不画。
use glam::Vec3;
use mw_landmark::{Draw, Landmarks, Name};
use mw_world::{BlockDef, BlockPos, ChunkPos, Registry};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

const AT: BlockPos = BlockPos::new(5000, 0, -3000);
const NAMES: [Name; 1] = [("tower", AT)];
const SIGHT: f32 = 1945.0;

fn landmarks() -> Landmarks {
    let mut registry = Registry::new();
    registry.register(BlockDef::solid("t:steel", 1)).unwrap();
    let mut all = Landmarks::new(Arc::new(registry), Arc::new(|t| t as u16), 1000);
    all.follow(&NAMES, |&(_, at)| {
        move |_: &Registry| {
            let steel = mw_world::BlockId(1);
            let legs = (0..200).flat_map(|y| [[0, y, 0], [30, y, 30]]);
            let deck = (0..31 * 31).map(|i| [i % 31, 200, i / 31]);
            legs.chain(deck)
                .map(|[x, y, z]| (at.offset([x, y, z]), steel))
                .collect()
        }
    });
    all
}

fn wait(all: &mut Landmarks, eye: Vec3, drawn: impl Fn(ChunkPos) -> bool) -> Draw {
    let start = Instant::now();
    loop {
        if let Some(draw) = all.frame(eye, SIGHT, &drawn).pop() {
            return draw;
        }
        assert!(start.elapsed() < Duration::from_secs(60), "一直没建好");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn eye(away: f32) -> Vec3 {
    Vec3::new(AT.x as f32 - away, 100.0, AT.z as f32)
}

#[test]
fn whole_from_afar_and_yields_to_real_chunks() {
    let mut all = landmarks();
    let first = wait(&mut all, eye(600.0), |_| false);
    assert!(!first.hidden);
    // 腿每一层都在，不只剩顶上的楼板。
    let mut shown: BTreeMap<_, _> = first
        .meshes
        .into_iter()
        .map(|m| (m.key, m.revision))
        .collect();
    let layers: std::collections::BTreeSet<i64> = shown.keys().map(|k| k[1]).collect();
    assert_eq!(layers, (0..=200 / 16).collect());
    assert!(all.reach(eye(600.0), SIGHT) > 600.0);
    // 没有变化时什么也不重传。
    let still = wait(&mut all, eye(600.0), |_| false);
    assert!(still.meshes.is_empty() && still.removed.is_empty());

    // 走远换更粗的一档，整座一起换。
    let far = wait(&mut all, eye(1500.0), |_| false);
    assert!(far.meshes.iter().all(|m| m.revision == 4));
    shown.retain(|k, _| !far.removed.contains(&k.map(|v| i32::try_from(v).unwrap())));
    shown.extend(far.meshes.into_iter().map(|m| (m.key, m.revision)));
    assert!(shown.values().all(|r| *r == 4));

    // 走近，下半截已经是真方块，只画上半截。
    let near = wait(&mut all, eye(100.0), |c| c.y < 6);
    assert!(!near.hidden && near.meshes.iter().all(|m| m.key[1] >= 6));
    assert!(near.removed.iter().filter(|k| k[1] < 6).count() >= 6);
    // 全是真方块时整个不画。
    assert!(wait(&mut all, eye(100.0), |_| true).hidden);
}

#[test]
fn fades_out_and_goes_away() {
    let mut all = landmarks();
    let away = wait(&mut all, eye(2500.0), |_| false);
    assert!(away.hidden && away.meshes.is_empty());
    assert_eq!(all.reach(eye(2500.0), SIGHT), 0.0);
    let sent = wait(&mut all, eye(600.0), |_| false).meshes.len();
    // 换维度再回来：重发，不重建。
    assert_eq!(all.withdraw(), [away.id]);
    assert_eq!(wait(&mut all, eye(600.0), |_| false).meshes.len(), sent);
    all.follow(&[], |_| |_: &Registry| Vec::new());
    assert!(all.frame(eye(600.0), SIGHT, |_| false).is_empty());
    assert_eq!(all.take_gone(), [away.id]);
}
