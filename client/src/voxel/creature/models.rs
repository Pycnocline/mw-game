//! 各种类的部件表。单位 1/40 格：脚底在原点，+X 是右侧，正面朝 -Z。

use super::pose::Bone::{self, Body, Head, LegBL, LegBR, LegFL, LegFR, Orbit, Tail, WingL, WingR};
use super::Species;

/// 颜色位，下标同 `TILE_SLOTS`。
#[derive(Clone, Copy)]
pub(super) enum Colour {
    Coat,
    Under,
    Trim,
    Dark,
    Accent,
    Eye,
}

use Colour::{Accent, Coat, Dark, Eye, Trim, Under};

#[derive(Clone, Copy)]
pub(super) struct Part {
    pub bone: Bone,
    pub lo: [f32; 3],
    pub hi: [f32; 3],
    pub colour: Colour,
    pub glow: bool,
}

const fn p(bone: Bone, lo: [f32; 3], hi: [f32; 3], colour: Colour) -> Part {
    Part {
        bone,
        lo,
        hi,
        colour,
        glow: false,
    }
}

const fn lit(bone: Bone, lo: [f32; 3], hi: [f32; 3]) -> Part {
    Part {
        bone,
        lo,
        hi,
        colour: Eye,
        glow: true,
    }
}

/// 工作犬：深胸细腰、竖耳长吻、翘尾、砖色项圈和挎包。
const HOUND: &[Part] = &[
    p(LegFL, [-8., 8., -13.], [-3., 18., -7.], Coat),
    p(LegFL, [-7.5, 2.5, -12.], [-3.5, 8., -8.], Under),
    p(LegFL, [-8., 0., -14.], [-3., 3., -7.5], Dark),
    p(LegFR, [3., 8., -13.], [8., 18., -7.], Coat),
    p(LegFR, [3.5, 2.5, -12.], [7.5, 8., -8.], Under),
    p(LegFR, [3., 0., -14.], [8., 3., -7.5], Dark),
    p(LegBL, [-8., 8., 7.], [-3., 19., 14.], Coat),
    p(LegBL, [-7.5, 2.5, 9.], [-3.5, 8., 13.], Under),
    p(LegBL, [-8., 0., 7.], [-3., 3., 13.5], Dark),
    p(LegBR, [3., 8., 7.], [8., 19., 14.], Coat),
    p(LegBR, [3.5, 2.5, 9.], [7.5, 8., 13.], Under),
    p(LegBR, [3., 0., 7.], [8., 3., 13.5], Dark),
    p(Body, [-7.5, 14., -14.], [7.5, 28., -1.], Coat),
    p(Body, [-6., 16., -1.], [6., 26., 13.], Coat),
    p(Body, [-5.5, 12.5, -12.], [5.5, 14.5, -2.], Under),
    p(Body, [-7.7, 23., -4.], [7.7, 28.4, 5.], Accent),
    p(Body, [7., 18., -3.], [9.5, 25., 4.], Accent),
    p(Head, [-5., 24., -17.], [5., 32., -10.], Coat),
    p(Head, [-5.4, 25., -16.], [5.4, 28., -11.], Accent),
    p(Head, [-1.5, 22., -17.], [1.5, 25.5, -16.], Trim),
    p(Head, [-6.5, 28., -24.], [6.5, 39., -13.], Coat),
    p(Head, [-3.5, 28., -30.], [3.5, 33., -24.], Under),
    p(Head, [-1.8, 31.5, -31.], [1.8, 33.8, -29.5], Dark),
    p(Head, [-4.8, 34., -24.5], [-2., 36.5, -24.], Dark),
    p(Head, [2., 34., -24.5], [4.8, 36.5, -24.], Dark),
    p(Head, [-7., 38., -19.], [-3., 44., -15.], Coat),
    p(Head, [3., 38., -19.], [7., 44., -15.], Coat),
    p(Head, [-6., 43., -18.5], [-4., 47., -15.5], Dark),
    p(Head, [4., 43., -18.5], [6., 47., -15.5], Dark),
    p(Tail, [-2., 24., 12.], [2., 28., 22.], Coat),
    p(Tail, [-1.8, 25., 21.], [1.8, 29., 27.], Under),
];

/// 乳畜：宽身短角，花斑、粉鼻、尾穗。
const DAIRY: &[Part] = &[
    p(LegFL, [-13., 4., -21.], [-6., 23., -13.], Coat),
    p(LegFL, [-13.2, 0., -21.2], [-5.8, 4., -12.8], Dark),
    p(LegFR, [6., 4., -21.], [13., 23., -13.], Coat),
    p(LegFR, [5.8, 0., -21.2], [13.2, 4., -12.8], Dark),
    p(LegBL, [-13., 4., 11.], [-6., 23., 19.], Coat),
    p(LegBL, [-13.2, 0., 10.8], [-5.8, 4., 19.2], Dark),
    p(LegBR, [6., 4., 11.], [13., 23., 19.], Coat),
    p(LegBR, [5.8, 0., 10.8], [13.2, 4., 19.2], Dark),
    p(Body, [-13., 20., -23.], [13., 43., 21.], Coat),
    p(Body, [-13.3, 30., -12.], [-12.8, 43.3, 4.], Accent),
    p(Body, [12.8, 24., 2.], [13.3, 38., 17.], Accent),
    p(Body, [-13.3, 22., 9.], [-12.8, 31., 19.], Accent),
    p(Body, [-4., 42.8, -2.], [10., 43.3, 16.], Accent),
    p(Body, [-7., 16., 3.], [7., 21., 15.], Under),
    p(Body, [-5., 14., 5.], [-3., 16.5, 7.], Under),
    p(Body, [3., 14., 5.], [5., 16.5, 7.], Under),
    p(Head, [-8., 33., -35.], [8., 49., -22.], Coat),
    p(Head, [-7., 32., -40.], [7., 40., -34.], Under),
    p(Head, [-4.5, 36., -40.5], [-2., 38., -40.], Dark),
    p(Head, [2., 36., -40.5], [4.5, 38., -40.], Dark),
    p(Head, [-6.5, 42., -35.5], [-3.5, 45., -35.], Dark),
    p(Head, [3.5, 42., -35.5], [6.5, 45., -35.], Dark),
    p(Head, [-2.5, 43., -35.3], [2.5, 49.3, -35.], Accent),
    p(Head, [-10., 47., -30.], [-7., 54., -27.], Trim),
    p(Head, [7., 47., -30.], [10., 54., -27.], Trim),
    p(Head, [-14., 42., -28.], [-8., 46., -25.], Accent),
    p(Head, [8., 42., -28.], [14., 46., -25.], Accent),
    p(Tail, [-1.5, 24., 21.], [1.5, 42., 24.], Coat),
    p(Tail, [-2.5, 17., 20.5], [2.5, 25., 25.], Dark),
];

/// 鞍、鞍垫和缰带，叠在乳畜上。
const SADDLE: &[Part] = &[
    p(Body, [-13.6, 34., -10.], [13.6, 44., 6.], Trim),
    p(Body, [-8., 43.5, -9.], [8., 46.5, 5.], Dark),
    p(Body, [-7., 46., 3.], [7., 49., 6.], Dark),
    p(Head, [-8.3, 38., -33.], [8.3, 40.5, -31.], Dark),
];

/// 家禽：圆身、红冠、橙喙，翅膀分开。
const FOWL: &[Part] = &[
    p(LegFL, [-4., 1., -1.], [-2., 8., 1.], Accent),
    p(LegFL, [-5., 0., -4.], [-1., 1.5, 1.5], Accent),
    p(LegFR, [2., 1., -1.], [4., 8., 1.], Accent),
    p(LegFR, [1., 0., -4.], [5., 1.5, 1.5], Accent),
    p(Body, [-6., 7., -7.], [6., 18., 8.], Coat),
    p(Body, [-5., 6., -5.], [5., 8., 6.], Under),
    p(Tail, [-4., 13., 7.], [4., 21., 11.], Coat),
    p(Tail, [-2.5, 18., 9.], [2.5, 25., 12.], Dark),
    p(WingL, [-8., 9., -4.], [-6., 16., 6.], Under),
    p(WingL, [-7.8, 10., 6.], [-6.2, 14., 9.], Dark),
    p(WingR, [6., 9., -4.], [8., 16., 6.], Under),
    p(WingR, [6.2, 10., 6.], [7.8, 14., 9.], Dark),
    p(Head, [-3.5, 15., -10.], [3.5, 26., -4.], Coat),
    p(Head, [-1.8, 19.5, -14.], [1.8, 22., -10.], Accent),
    p(Head, [-1., 15.5, -11.5], [1., 19.5, -10.], Trim),
    p(Head, [-1., 26., -9.], [1., 29.5, -5.], Trim),
    p(Head, [-3.8, 22., -9.], [-3.4, 24., -7.], Dark),
    p(Head, [3.4, 22., -9.], [3.8, 24., -7.], Dark),
];

/// 震荡者：矮壮的四足电容体，胸口和两根线圈发光。
const SHOCKER: &[Part] = &[
    p(LegFL, [-13., 0., -10.], [-7., 15., -4.], Dark),
    p(LegFR, [7., 0., -10.], [13., 15., -4.], Dark),
    p(LegBL, [-13., 0., 4.], [-7., 15., 10.], Dark),
    p(LegBR, [7., 0., 4.], [13., 15., 10.], Dark),
    p(Body, [-11., 12., -10.], [11., 34., 10.], Coat),
    p(Body, [-12., 18., -9.], [12., 22., 9.], Accent),
    p(Body, [-12., 27., -9.], [12., 31., 9.], Accent),
    lit(Body, [-4., 17., -11.], [4., 25., -10.]),
    p(Head, [-8., 33., -11.], [8., 44., 6.], Under),
    p(Head, [-9., 42., -12.], [9., 46., 7.], Coat),
    lit(Head, [-5.5, 37., -11.6], [-2., 40., -11.]),
    lit(Head, [2., 37., -11.6], [5.5, 40., -11.]),
    p(Head, [-7.5, 46., -3.], [-5., 56., -0.5], Accent),
    p(Head, [5., 46., -3.], [7.5, 56., -0.5], Accent),
    lit(Head, [-8.5, 56., -4.], [-4., 60., 0.5]),
    lit(Head, [4., 56., -4.], [8.5, 60., 0.5]),
    p(Tail, [-3., 16., 10.], [3., 22., 17.], Trim),
];

/// 瞬移者：细长的影子身形，独眼，身边绕着碎晶。
const BLINKER: &[Part] = &[
    p(LegFL, [-5., 0., -2.], [-1.5, 26., 2.], Coat),
    p(LegFR, [1.5, 0., -2.], [5., 26., 2.], Coat),
    p(Body, [-6., 25., -3.5], [6., 46., 3.5], Coat),
    p(Body, [-3., 30., -4.], [3., 42., -3.5], Under),
    p(WingL, [-10., 22., -2.], [-7., 45., 2.], Dark),
    p(WingR, [7., 22., -2.], [10., 45., 2.], Dark),
    p(Head, [-7., 48., -6.], [7., 62., 6.], Coat),
    p(Head, [-8., 60., -7.], [8., 65., 7.], Dark),
    lit(Head, [-3.5, 52., -6.8], [3.5, 57., -6.]),
    lit(Orbit, [-17., 38., -2.], [-13., 44., 2.]),
    lit(Orbit, [13., 46., -2.], [16., 51., 2.]),
    lit(Orbit, [-2., 30., 13.], [2., 35., 16.]),
];

/// 一种生物的全部部件。
pub(super) fn parts(species: Species) -> impl Iterator<Item = &'static Part> {
    let (base, extra): (&[Part], &[Part]) = match species {
        Species::Hound => (HOUND, &[]),
        Species::Dairy => (DAIRY, &[]),
        Species::Mount => (DAIRY, SADDLE),
        Species::Fowl => (FOWL, &[]),
        Species::Shocker => (SHOCKER, &[]),
        Species::Blinker => (BLINKER, &[]),
    };
    base.iter().chain(extra)
}
