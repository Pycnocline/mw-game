//! 机器的立体造型：静止的机身加会动的部件。
//!
//! 一台机器是一份纯数据 [`Rig`]：占几格、由哪些组构成；每组有若干实体（方盒或棱柱），
//! 带动作的组按游戏时间直接算出姿态（见 [`motion`]），不保存任何逐帧状态。
//! 静止的组并进区块网格，和普通方块一起画、一起投影；会动的组走动态网格。
//! 本模块不认识玩法：宿主只告诉它机器在哪、朝哪、是什么状态。坐标单位 1/16 格，机器正面朝北（-Z）。

pub mod motion;
mod occlude;
mod solid;
pub mod stage;

use crate::voxel::mesh::MeshPart;
use glam::{Mat4, Vec3};
use motion::Op;
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};

/// 每格的造型单位数。
pub const UNITS: f32 = 16.;

/// 机器此刻的样子。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Look {
    /// 正在加工：部件运动。
    #[default]
    Run,
    /// 缺料或产物堆满：部件停在原位。
    Idle,
    /// 故障：部件停住，换上故障专用的组。
    Fault,
}

/// 一个实体。
#[derive(Clone, Debug, Deserialize)]
pub struct Solid {
    /// 方盒的两角，或棱柱的包围信息，见 [`Form`]。
    #[serde(flatten)]
    pub form: Form,
    /// 各面的贴图名；键为 `all`、`side`、`up`、`down`、`north`、`south`、`east`、`west`。棱柱用 `all` 与 `cap`。
    pub tex: BTreeMap<String, String>,
    /// 自身转角：轴、度数、支点。
    #[serde(default)]
    pub turn: Option<Turn>,
    /// 自发光。
    #[serde(default)]
    pub glow: bool,
}

/// 实体的形状。
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    /// 方盒：`[x0, y0, z0, x1, y1, z1]`。
    Box([f32; 6]),
    /// 棱柱（圆筒、轮圈）。
    Drum(Drum),
}

/// 沿一条轴的棱柱；`hollow` 大于零时是空心圈。
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Drum {
    pub axis: motion::Axis,
    /// 轴线经过的点，沿轴方向的分量不用。
    pub at: [f32; 3],
    pub radius: f32,
    #[serde(default)]
    pub hollow: f32,
    /// 沿轴的起止。
    pub span: [f32; 2],
    pub sides: u32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Turn {
    pub axis: motion::Axis,
    pub deg: f32,
    pub pivot: [f32; 3],
}

/// 一起动的一组实体。
#[derive(Clone, Debug, Deserialize)]
pub struct Group {
    /// 从里到外依次施加的动作；为空表示静止。
    #[serde(default)]
    pub ops: Vec<Op>,
    pub solids: Vec<Solid>,
    /// 只在这些状态下出现；为空表示总在。
    #[serde(default)]
    pub when: Vec<Look>,
    /// 停机时也照常动，例如故障冒的黑烟、闪烁的警示灯。
    #[serde(default)]
    pub always: bool,
}

/// 一台机器的造型。
#[derive(Clone, Debug, Deserialize)]
pub struct Rig {
    /// 占用的格数：东西、上下、南北。
    pub size: [u32; 3],
    pub groups: Vec<Group>,
}

/// 摆在世界里的一台。
#[derive(Clone, Copy, Debug)]
pub struct Placed {
    /// 占用范围的西、下、北角。
    pub at: [f32; 3],
    /// 从上往下看，逆时针转几个直角。
    pub turns: u8,
    pub look: Look,
    /// 游戏时间，秒。停机时传停下的那一刻。
    pub seconds: f32,
    /// 不受停机影响的时钟，给 [`Group::always`] 的组用，秒。
    pub clock: f32,
    /// 方块光与天光，0..=255。
    pub light: [u8; 2],
}

impl Rig {
    /// 静止的部分加进 `out`，坐标相对 `origin`。`slots` 是贴图名到驻留槽位的表。
    pub fn still(&self, p: &Placed, origin: [f32; 3], slots: &Slots, out: &mut MeshPart) {
        self.emit(p, origin, slots, out, false);
    }

    /// 会动的部分按 `p.seconds` 的姿态加进 `out`。
    pub fn moving(&self, p: &Placed, origin: [f32; 3], slots: &Slots, out: &mut MeshPart) {
        self.emit(p, origin, slots, out, true);
    }

    fn emit(&self, p: &Placed, origin: [f32; 3], slots: &Slots, out: &mut MeshPart, moves: bool) {
        let world = self.stand(p, origin);
        let shown = |g: &&Group| g.when.is_empty() || g.when.contains(&p.look);
        let around = occlude::Around::of(
            self.groups
                .iter()
                .filter(shown)
                .filter(|g| g.ops.is_empty()),
        );
        for g in self.groups.iter().filter(shown) {
            if g.ops.is_empty() == moves {
                continue;
            }
            let seconds = if g.always { p.clock } else { p.seconds };
            let pose = g
                .ops
                .iter()
                .fold(Mat4::IDENTITY, |m, op| op.at(seconds) * m);
            // 缩成一点的烟团不出面。
            if pose.determinant().abs() < 1e-6 {
                continue;
            }
            let near = (!moves).then_some(&around);
            for s in &g.solids {
                solid::push(s, world * pose, slots, p.light, near, out);
            }
        }
    }

    /// 造型单位到网格坐标：绕占用范围的中心转，转完仍贴着 `at` 那个角。
    fn stand(&self, p: &Placed, origin: [f32; 3]) -> Mat4 {
        let [w, _, d] = self.size.map(|n| n as f32);
        let (tw, td) = if p.turns % 2 == 0 { (w, d) } else { (d, w) };
        let at = Vec3::from(p.at) - Vec3::from(origin);
        Mat4::from_translation(at + Vec3::new(tw / 2., 0., td / 2.))
            * Mat4::from_rotation_y(f32::from(p.turns % 4) * std::f32::consts::FRAC_PI_2)
            * Mat4::from_translation(Vec3::new(-w / 2., 0., -d / 2.))
            * Mat4::from_scale(Vec3::splat(1. / UNITS))
    }
}

/// 贴图名到驻留槽位；查不到的画成 0 号缺失贴图。
pub type Slots = HashMap<String, u16>;

/// 一份造型文件：名称到造型。
pub fn parse(text: &str) -> Result<BTreeMap<String, Rig>, String> {
    serde_json::from_str(text).map_err(|e| format!("机器造型：{e}"))
}

/// 造型里用到的全部贴图名，去重、有序。
pub fn textures(rigs: &BTreeMap<String, Rig>) -> Vec<String> {
    let solids = rigs
        .values()
        .flat_map(|r| &r.groups)
        .flat_map(|g| &g.solids);
    let names: std::collections::BTreeSet<_> = solids.flat_map(|s| s.tex.values()).collect();
    names.into_iter().cloned().collect()
}
