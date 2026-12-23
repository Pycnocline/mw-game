use super::*;
use mw_stream::StreamConfig;

fn game() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 1,
        ..StreamConfig::default()
    };
    VoxelGame::new(7, cfg).unwrap()
}

fn boom(charges: u32, spots: u8) -> Boom {
    let mut samples = Boom::default().samples;
    (samples[0], samples[1]) = ([0.5, 4.5, 0.5], [2.5, 4.5, 2.5]);
    Boom {
        at: [1.5, 4.5, 1.5],
        charges,
        samples,
        spots,
    }
}

#[test]
fn charges_are_shared_between_the_sampled_spots() {
    let two = spots(&boom(10, 2));
    assert_eq!(two.len(), 2);
    assert!(two.iter().all(|b| b.charges == 5.));
    // 联机认出的爆炸可能没有分开的位置。
    let one = spots(&boom(3, 0));
    assert_eq!((one.len(), one[0].at.x, one[0].charges), (1, 1.5, 3.));
}

#[test]
fn a_pile_is_measured_from_the_corner_that_went_first() {
    // 宽 10、高 4、深 6，角上那个刚炸掉。
    let inside = |p: IVec3| p.cmpge(IVec3::ZERO).all() && p.cmplt(IVec3::new(10, 4, 6)).all();
    let whole = pile(IVec3::ZERO, &|p| p != IVec3::ZERO && inside(p));
    assert_eq!(whole.charges, 240.);
    assert_eq!(whole.middle, Vec3::new(5., 2., 3.));
    let alone = pile(IVec3::ZERO, &|_| false);
    assert_eq!((alone.charges, alone.middle), (1., Vec3::splat(0.5)));
}

#[test]
fn without_the_top_tier_common_particles_keep_the_job() {
    let game = game();
    let mut view = BlastView::default();
    let events = [FxEvent::Boom {
        boom: Box::new(boom(1, 1)),
    }];
    let camera = [Vec3::ZERO, Vec3::X];
    view.update(&game, &events, &Settings::default(), camera, 0.1);
    assert!(!view.active() && view.chips.count() == 0);
    assert_eq!(view.shake(&Settings::default(), Vec3::X, Vec3::Y), Vec3::X);
}

#[test]
fn shaking_can_be_switched_off() {
    let mut view = BlastView {
        active: true,
        felt: 1.,
        ..BlastView::default()
    };
    let blast = Blast {
        at: Vec3::ZERO,
        charges: 1.,
    };
    view.stage
        .explode(&[blast], pile(IVec3::ZERO, &|_| false), &|_| false);
    view.stage.frame(0.02, &[], Vec3::X, &|_| false);
    let mut settings = Settings::default();
    let shaken = view.shake(&settings, Vec3::X, Vec3::Y);
    assert!(shaken != Vec3::X && shaken.dot(Vec3::X) > 0.999);
    settings.accessibility.blast_shake = false;
    assert_eq!(view.shake(&settings, Vec3::X, Vec3::Y), Vec3::X);
}
