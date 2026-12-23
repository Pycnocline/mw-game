use super::*;

fn flat(p: IVec3) -> bool {
    p.y < 60
}

fn at(x: f32) -> Blast {
    Blast {
        at: Vec3::new(x, 60.5, 0.5),
        charges: 1.,
    }
}

fn pile(x: f32, charges: f32) -> Pile {
    Pile {
        middle: at(x).at,
        charges,
    }
}

fn run(stage: &mut Stage, seconds: f32) -> Show {
    let mut last = Show::default();
    for _ in 0..(seconds * 60.) as u32 {
        last = stage.frame(1. / 60., &[], Vec3::X, &flat);
    }
    last
}

#[test]
fn a_blast_shows_then_clears_completely() {
    let mut stage = Stage::default();
    assert!(!run(&mut stage, 0.1).any());
    stage.explode(&[at(0.5)], pile(0.5, 1.), &flat);
    let show = stage.frame(1. / 60., &[], Vec3::X, &flat);
    assert!(show.smoky && show.work.seed && show.work.fresh);
    assert_eq!(show.work.sources.len(), 2, "一处火，一处扬尘");
    assert!(show.sparks.len() > 20);
    assert!(stage.sway()[0].abs() < 0.02);
    assert!(!run(&mut stage, LINGER + 0.5).any(), "散尽后不再占开销");
}

#[test]
fn frame_rate_does_not_change_how_much_is_computed() {
    for fps in [30., 60., 144., 240.] {
        let mut stage = Stage::default();
        stage.explode(&[at(0.5)], pile(0.5, 1.), &flat);
        let steps: u32 = (0..fps as u32)
            .map(|_| stage.frame(1. / fps, &[], Vec3::X, &flat).work.steps)
            .sum();
        assert!((59..=61).contains(&steps), "{fps} 帧时走了 {steps} 步");
    }
    let mut stage = Stage::default();
    stage.explode(&[at(0.5)], pile(0.5, 1.), &flat);
    let show = stage.frame(2., &[], Vec3::X, &flat);
    assert_eq!(show.work.steps, MOST_STEPS, "卡顿时不补算");
}

#[test]
fn many_charges_cost_no_more_than_one() {
    let mut stage = Stage::default();
    for step in 0..200 {
        let spots: Vec<Blast> = (0..40)
            .map(|k| Blast {
                at: Vec3::new((k * 3) as f32 - 60., 62., (step % 20) as f32),
                charges: 100.,
            })
            .collect();
        stage.explode(&spots, pile(0.5, 50_000.), &flat);
        let show = stage.frame(1. / 60., &[], Vec3::X, &flat);
        assert!(show.work.sources.len() <= SOURCES);
        assert!(show.bursts.len() <= BURSTS);
        assert!(show.sparks.len() <= crate::show::SPARKS);
        assert!(show.work.steps <= MOST_STEPS);
    }
    assert!(stage.shake < 0.2, "连着炸时镜头只轻轻颤");
}

#[test]
fn a_blast_outside_grows_the_field_and_carries_the_old_smoke() {
    let mut stage = Stage::default();
    stage.explode(&[at(0.5)], pile(0.5, 1.), &flat);
    let before = stage.frame(1. / 60., &[], Vec3::X, &flat);
    stage.explode(&[at(30.5)], pile(30.5, 1.), &flat);
    let after = stage.frame(1. / 60., &[], Vec3::X, &flat);
    assert!(after.cell > before.cell && !after.work.fresh);
    // 同一点在新旧两个场里要对得上。
    let [x, _, _, k] = after.work.step.unwrap().remap;
    let place = 5.;
    let old = (place - before.corner.x) / before.cell;
    let new = (place - after.corner.x) / after.cell;
    assert!((new * k + x - old).abs() < 1e-3);
    let next = stage.frame(1. / 60., &[], Vec3::X, &flat);
    assert_eq!(next.work.step.unwrap().remap, [0., 0., 0., 1.], "只搬一次");
}

#[test]
fn too_far_away_starts_over() {
    let mut stage = Stage::default();
    stage.explode(&[at(0.5)], pile(0.5, 1.), &flat);
    stage.frame(1. / 60., &[], Vec3::X, &flat);
    stage.explode(&[at(900.5)], pile(900.5, 1.), &flat);
    let show = stage.frame(1. / 60., &[], Vec3::X, &flat);
    assert!(show.work.fresh);
    assert_eq!(show.cell, feel::FINEST);
}

#[test]
fn work_the_screen_skipped_is_not_lost() {
    let shared = crate::Shared::default();
    let mut stage = Stage::default();
    stage.explode(&[at(0.5)], pile(0.5, 1.), &flat);
    shared.put(stage.frame(1. / 60., &[], Vec3::X, &flat));
    shared.put(stage.frame(1. / 60., &[], Vec3::X, &flat));
    let show = shared.take();
    assert!(show.work.fresh && show.work.seed);
    assert_eq!(show.work.sources.len(), 2);
    assert_eq!(show.work.steps, 2);
    assert_eq!(shared.take().work.steps, 0, "同一份不算两遍");
}

#[test]
fn a_chain_from_one_corner_keeps_the_whole_pile_inside() {
    let mut stage = Stage::default();
    let corner = at(25.);
    stage.explode(&[corner], pile(0., 50_000.), &flat);
    let first = stage.frame(1. / 60., &[], Vec3::X, &flat);
    let reach = feel::reach(first.cell).x;
    let west = first.base.x as f32 + first.corner.x;
    // 正中在堆的正中，两边留得一样多。
    assert!(
        (west + reach / 2.).abs() < 1.5,
        "场的正中在 {}",
        west + reach / 2.
    );
    stage.explode(&[at(-25.)], pile(-20., 9_000.), &flat);
    let last = stage.frame(1. / 60., &[], Vec3::X, &flat);
    assert_eq!(last.corner, first.corner, "烧到另一头也不用挪");
}
