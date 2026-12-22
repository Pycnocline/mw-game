//! 三套原创外观的部件表。坐标是站直时的模型坐标，单位 1/40 格：
//! 脚底在原点，右手一侧为 +X，正面朝 -Z，总高 72（1.8 格）。

/// 模型单位换成格。
pub(super) const UNIT: f32 = 1. / 40.;

/// 骨头。成对的先左后右。
#[derive(Clone, Copy)]
pub(super) enum Bone {
    Hips,
    Torso,
    Head,
    ArmL,
    ArmR,
    ForeL,
    ForeR,
    ThighL,
    ThighR,
    ShinL,
    ShinR,
}

impl Bone {
    pub(super) const COUNT: usize = 11;
}

/// 贴图槽，名字见 [`TILE_NAMES`]。
#[derive(Clone, Copy)]
pub(super) enum Tile {
    Face,
    Skin,
    Hair,
    Coat,
    CoatFront,
    CoatBack,
    Sleeve,
    Pants,
    Boot,
    Glove,
    Accent,
    Metal,
    Pack,
    Lens,
}

/// 每套外观要的贴图后缀，完整名字是 `base:player_{外观}_{后缀}`。
pub const TILE_NAMES: [&str; 14] = [
    "face",
    "skin",
    "hair",
    "coat",
    "coat_front",
    "coat_back",
    "sleeve",
    "pants",
    "boot",
    "glove",
    "accent",
    "metal",
    "pack",
    "lens",
];

#[derive(Clone, Copy)]
pub(super) struct Part {
    pub bone: Bone,
    pub lo: [f32; 3],
    pub hi: [f32; 3],
    pub all: Tile,
    pub top: Option<Tile>,
    pub front: Option<Tile>,
    pub back: Option<Tile>,
    pub glow: bool,
}

/// 可选的外观。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Style {
    /// 锻炉技师：炭灰工装、橙色工作背心、额上护目镜。
    #[default]
    Smith,
    /// 拓荒者：赭色长外套、砖红围巾、背着行囊。
    Ranger,
    /// 外勤服：米白护甲片、深色内衬、琥珀色面罩。
    Suit,
}

impl Style {
    pub const ALL: [Self; 3] = [Self::Smith, Self::Ranger, Self::Suit];

    /// 贴图名里的那一段。
    pub fn key(self) -> &'static str {
        match self {
            Self::Smith => "smith",
            Self::Ranger => "ranger",
            Self::Suit => "suit",
        }
    }

    pub(super) fn parts(self) -> Vec<Part> {
        let mut out = Vec::with_capacity(48);
        body(&mut out, self);
        match self {
            Self::Smith => smith(&mut out),
            Self::Ranger => ranger(&mut out),
            Self::Suit => suit(&mut out),
        }
        out
    }
}

fn part(bone: Bone, lo: [f32; 3], hi: [f32; 3], all: Tile) -> Part {
    Part {
        bone,
        lo,
        hi,
        all,
        top: None,
        front: None,
        back: None,
        glow: false,
    }
}

/// 左右各一份：给的是右边那份（x 为正），`bone` 给左边的那根。
fn pair(out: &mut Vec<Part>, bone: Bone, lo: [f32; 3], hi: [f32; 3], all: Tile) {
    let right = match bone {
        Bone::ArmL => Bone::ArmR,
        Bone::ForeL => Bone::ForeR,
        Bone::ThighL => Bone::ThighR,
        Bone::ShinL => Bone::ShinR,
        other => other,
    };
    out.push(part(
        bone,
        [-hi[0], lo[1], lo[2]],
        [-lo[0], hi[1], hi[2]],
        all,
    ));
    out.push(part(right, lo, hi, all));
}

/// 三套共用的身体。
fn body(out: &mut Vec<Part>, style: Style) {
    use Bone::*;
    use Tile::*;
    pair(out, ThighL, [0.6, 16., -3.4], [7.8, 32., 3.4], Pants);
    pair(out, ShinL, [1., 5., -3.1], [7.4, 17., 3.1], Pants);
    pair(out, ShinL, [0.6, 0., -5.2], [8., 6., 3.6], Boot);
    out.push(part(Hips, [-7.8, 30., -4.2], [7.8, 36.5, 4.2], Pants));
    out.push(part(Torso, [-7.4, 36., -4.], [7.4, 44., 4.], Coat));
    let mut chest = part(Torso, [-8.8, 43., -4.8], [8.8, 55., 4.8], Coat);
    (chest.front, chest.back) = (Some(CoatFront), Some(CoatBack));
    out.push(chest);
    out.push(part(Torso, [-2.6, 54.5, -2.6], [2.6, 58., 2.6], Skin));
    if style != Style::Suit {
        let mut head = part(Head, [-6.4, 57., -6.4], [6.4, 69.6, 6.4], Skin);
        head.front = Some(Face);
        out.push(head);
    }
    pair(out, ArmL, [9., 42.5, -2.9], [14.4, 55., 2.9], Sleeve);
    pair(out, ForeL, [9.3, 33., -2.6], [14.2, 43., 2.6], Sleeve);
    pair(out, ForeL, [9.5, 28., -2.4], [14., 33.5, 2.4], Glove);
}

fn smith(out: &mut Vec<Part>) {
    use Bone::*;
    use Tile::*;
    // 头发：顶盖、后脑和鬓角。
    out.push(part(Head, [-6.9, 68.4, -6.9], [6.9, 72., 7.], Hair));
    out.push(part(Head, [-6.9, 60.5, 3.6], [6.9, 68.4, 7.], Hair));
    pair(out, Head, [6.2, 63., -2.], [6.9, 68.4, 3.6], Hair);
    // 推到额头上的护目镜。
    out.push(part(Head, [-7.2, 67., -7.2], [7.2, 68.8, 7.3], Glove));
    pair(out, Head, [0.9, 66.2, -8.3], [5., 69.6, -7.], Metal);
    pair(out, Head, [1.7, 66.9, -8.6], [4.2, 68.9, -8.2], Lens);
    // 背心的肩片、腰带和扣子、胯边的工具包。
    pair(out, Torso, [4.2, 53.6, -5.1], [8.9, 56., 5.1], Accent);
    out.push(part(Torso, [-7.9, 35.6, -4.5], [7.9, 38.4, 4.5], Glove));
    out.push(part(Torso, [-2., 35.4, -5.1], [2., 38.6, -4.4], Metal));
    out.push(part(Hips, [7.6, 28., -2.6], [10.6, 35.5, 2.8], Pack));
    // 卷起的袖口、护膝和靴口。
    pair(out, ForeL, [9., 38.6, -3.1], [14.6, 41.4, 3.1], Accent);
    pair(out, ShinL, [1.4, 13.5, -4.2], [7., 19., -3.], Metal);
    pair(out, ShinL, [0.8, 5.4, -3.7], [7.8, 7.4, 3.7], Glove);
}

fn ranger(out: &mut Vec<Part>) {
    use Bone::*;
    use Tile::*;
    out.push(part(Head, [-6.9, 68., -6.9], [6.9, 71.8, 7.], Hair));
    out.push(part(Head, [-6.9, 59., 3.4], [6.9, 68., 7.], Hair));
    pair(out, Head, [6.2, 61., -2.4], [6.9, 68., 3.4], Hair);
    out.push(part(Head, [-2.2, 56., 7.], [2.2, 66., 9.6], Hair));
    // 围巾和垂下来的一截。
    out.push(part(Torso, [-5.8, 53., -5.8], [5.8, 58.4, 5.6], Accent));
    out.push(part(Torso, [1.2, 44., -6.], [5., 53.4, -4.9], Accent));
    // 长外套的下摆：后片和两侧，前面敞开。
    out.push(part(Hips, [-8.6, 19., 3.2], [8.6, 37., 5.2], Coat));
    pair(out, Hips, [7.4, 21., -4.4], [9., 37., 3.2], Coat);
    out.push(part(Torso, [-7.9, 36., -4.5], [7.9, 38.6, 4.5], Glove));
    out.push(part(Torso, [-1.8, 35.8, -5.], [1.8, 38.8, -4.4], Metal));
    // 行囊、卷毯和背带。
    out.push(part(Torso, [-6.8, 39., 4.8], [6.8, 52., 10.4], Pack));
    out.push(part(Torso, [-8.4, 52., 4.6], [8.4, 56.6, 10.], Accent));
    pair(out, Torso, [4.6, 44., -5.3], [6.6, 55.4, 5.3], Glove);
    // 高筒靴。
    pair(out, ShinL, [0.8, 5., -3.7], [7.8, 14., 3.7], Boot);
    pair(out, ShinL, [0.6, 13., -3.9], [8., 15.4, 3.9], Glove);
}

fn suit(out: &mut Vec<Part>) {
    use Bone::*;
    use Tile::*;
    // 全盔和发光面罩。
    let mut helmet = part(Head, [-7.2, 56.6, -7.], [7.2, 72., 7.4], Coat);
    helmet.front = Some(Metal);
    out.push(helmet);
    let mut visor = part(Head, [-5.8, 60.6, -7.8], [5.8, 68., -6.9], Lens);
    visor.glow = true;
    out.push(visor);
    pair(out, Head, [7., 61.5, -2.6], [8.4, 67., 2.6], Accent);
    // 胸甲、肩甲、护臂和护胫。
    out.push(part(Torso, [-7.6, 45., -6.2], [7.6, 54., -4.6], Coat));
    let mut core = part(Torso, [-1.6, 48., -6.7], [1.6, 51.2, -6.1], Lens);
    core.glow = true;
    out.push(core);
    pair(out, ArmL, [8.8, 49.6, -3.8], [16., 57., 3.8], Coat);
    pair(out, ForeL, [8.9, 33.4, -3.2], [14.8, 39.6, 3.2], Coat);
    pair(out, ShinL, [0.7, 6., -4.1], [7.7, 17.6, -2.6], Coat);
    pair(out, ThighL, [6.6, 21., -2.6], [8.4, 30., 2.6], Coat);
    out.push(part(Torso, [-7.9, 35.6, -4.4], [7.9, 38., 4.4], Accent));
    // 背后的供能包和两条灯。
    out.push(part(Torso, [-6., 39.5, 4.7], [6., 53.5, 8.6], Pack));
    for x in [-4.2, 2.6] {
        let mut strip = part(Torso, [x, 42., 8.5], [x + 1.6, 51., 9.], Lens);
        strip.glow = true;
        out.push(strip);
    }
}
