//! 机器造型的公开约定：姿态只看时间、静动分开、停机停住、转向不出占用范围。

use glam::{Mat4, Vec3};
use mw_scene::voxel::parts::{PartFrame, PART_BYTES};
use mw_scene::voxel::rig::crowd::{Crowd, Stand, Viewpoint};
use mw_scene::voxel::rig::{motion::Op, parse, textures, Look, Placed, Rig, Slots};
use mw_scene::voxel::vertex::{turned_normal, NORMALS, TURNED_FIRST};
use mw_scene::voxel::{Frustum, MeshPart};

/// 一格宽两格长：静止底座，绕竖轴每 2 秒一圈的横杆，故障时才有、停机也动的烟。
const SAMPLE: &str = r#"{"mill":{"size":[1,1,2],"groups":[
  {"solids":[{"box":[0,0,0,16,4,32],"tex":{"all":"a","up":"b"}}]},
  {"ops":[{"spin":{"axis":"y","pivot":[8,0,8],"period":2.0}}],
   "solids":[{"box":[8,5,7,14,6,9],"tex":{"all":"a"}}]},
  {"ops":[{"slide":{"dir":[0,1,0],"curve":{"period":1.0,"keys":[[0,0],[1,8]]}}}],
   "when":["fault"],"always":true,
   "solids":[{"drum":{"axis":"y","at":[8,0,8],"radius":2,"span":[6,8],"sides":8},"tex":{"all":"c"}}]}]}}"#;

fn sample() -> Rig {
    parse(SAMPLE).unwrap().remove("mill").unwrap()
}

fn slots() -> Slots {
    [("a", 1), ("b", 2), ("c", 3)]
        .map(|(n, i)| (n.to_string(), i))
        .into()
}

fn placed(look: Look, seconds: f32, turns: u8) -> Placed {
    Placed {
        at: [10., 20., 30.],
        turns,
        tilt: glam::Quat::IDENTITY,
        look,
        seconds,
        clock: seconds,
        light: [0, 255],
    }
}

fn crowd() -> Crowd {
    Crowd::new(&parse(SAMPLE).unwrap(), &slots())
}

/// 从 `eye` 朝 `to` 看。
fn from(eye: Vec3, to: Vec3) -> Viewpoint {
    let lens = Mat4::perspective_rh(1.2, 1.6, 0.05, 2000.);
    let look = Mat4::look_at_rh(eye, to, Vec3::Y);
    Viewpoint {
        eye,
        frustum: Frustum::from_view_proj(lens * look),
    }
}

const AT: Vec3 = Vec3::new(10., 20., 30.);

fn pose(crowd: &mut Crowd, all: &[Placed], view: &Viewpoint) -> PartFrame {
    let rig = crowd.find("mill").unwrap();
    let stands: Vec<Stand> = (0..)
        .zip(all)
        .map(|(id, p)| Stand {
            id,
            rig,
            placed: *p,
        })
        .collect();
    let mut out = PartFrame::default();
    crowd.pose(&stands, view, &mut out);
    out
}

/// 会动的部件按姿态摆好后的样子，和显卡画的一致。
fn moving(p: &Placed) -> MeshPart {
    let mut crowd = crowd();
    let frame = pose(&mut crowd, &[*p], &from(AT + Vec3::new(3., 3., 6.), AT));
    let mut out = MeshPart::default();
    for run in &frame.runs {
        let shape = &crowd.shapes()[run.shape as usize];
        for i in &frame.instances[run.first as usize..(run.first + run.count) as usize] {
            let base = out.vertices.len() as u32;
            let row =
                |r: [f64; 4], v: Vec3| Vec3::new(r[0] as f32, r[1] as f32, r[2] as f32).dot(v);
            out.vertices.extend(shape.vertices.iter().map(|v| {
                let (at, n) = (Vec3::from(v.pos), shown(v.normal));
                let mut v = *v;
                v.pos = i.rows.map(|r| row(r, at) + r[3] as f32);
                v.normal = turned_normal(Vec3::from(i.rows.map(|r| row(r, n))).normalize());
                v
            }));
            out.indices.extend(shape.indices.iter().map(|i| i + base));
        }
    }
    out
}

/// 顶点里离转轴最远的那些点的平均位置，相对转轴。
fn tip(part: &MeshPart) -> Vec3 {
    let hub = Vec3::new(10.5, 0., 30.5);
    let flat = |v: Vec3| Vec3::new(v.x - hub.x, 0., v.z - hub.z);
    let ends: Vec<Vec3> = part
        .vertices
        .iter()
        .map(|v| flat(Vec3::from(v.pos)))
        .filter(|v| v.length() > 0.3)
        .collect();
    ends.iter().sum::<Vec3>() / ends.len() as f32
}

#[test]
fn a_quarter_period_turns_the_bar_a_quarter_turn() {
    // 右手系绕 +Y 转四分之一圈，+X 转到 -Z。
    let (a, b) = (
        tip(&moving(&placed(Look::Run, 0., 0))),
        tip(&moving(&placed(Look::Run, 0.5, 0))),
    );
    assert!(a.x > 0.3 && a.z.abs() < 1e-3, "{a}");
    assert!(b.z < -0.3 && b.x.abs() < 1e-3, "{b}");
}

#[test]
fn a_pose_depends_only_on_time() {
    let far = moving(&placed(Look::Run, 3.25, 0));
    moving(&placed(Look::Run, 99., 0));
    assert_eq!(far, moving(&placed(Look::Run, 3.25, 0)));
    let same = |(a, b): (f32, f32)| (a - b).abs() < 1e-4;
    let later = moving(&placed(Look::Run, 5.25, 0));
    for (a, b) in far.vertices.iter().zip(&later.vertices) {
        assert!(a.pos.into_iter().zip(b.pos).all(same));
    }
}

#[test]
fn fault_groups_show_only_when_broken_and_keep_their_own_clock() {
    let mut p = placed(Look::Fault, 1., 0);
    let calm = moving(&placed(Look::Run, 1., 0)).vertices.len();
    let first = moving(&p);
    assert!(first.vertices.len() > calm);
    p.clock += 0.3;
    let second = moving(&p);
    let height = |m: &MeshPart| m.vertices.iter().map(|v| v.pos[1]).fold(0., f32::max);
    // 1.0 秒正好回到起点；0.3 秒升 8×0.3 个单位。
    assert!((height(&second) - height(&first) - 2.4 / 16.).abs() < 1e-4);
    assert_eq!(tip(&first).x, tip(&second).x);
}

#[test]
fn still_parts_stay_inside_the_footprint_at_every_turn() {
    for turns in 0..4 {
        let mut out = MeshPart::default();
        sample().still(&placed(Look::Run, 0., turns), [0.; 3], &slots(), &mut out);
        assert!(out.is_valid() && !out.is_empty());
        let size = if turns % 2 == 0 {
            [1., 1., 2.]
        } else {
            [2., 1., 1.]
        };
        for v in &out.vertices {
            for k in 0..3 {
                let at = v.pos[k] - [10., 20., 30.][k];
                assert!(
                    (-1e-4..=size[k] + 1e-4).contains(&at),
                    "转 {turns}：{:?}",
                    v.pos
                );
            }
        }
        assert!(
            out.vertices.iter().any(|v| v.tile == 2) && out.vertices.iter().all(|v| v.tile != 3)
        );
    }
}

/// 着色器 `normal_of` 的还原方式。
fn shown(code: u8) -> Vec3 {
    if code < 6 {
        return Vec3::from(NORMALS[usize::from(code)].map(|v| v as f32));
    }
    let k = code - TURNED_FIRST;
    let turn = f32::from(k % 30) / 30. * std::f32::consts::TAU;
    let rise = ((f32::from(k / 30) + 0.5) / 8. - 0.5) * std::f32::consts::PI;
    Vec3::new(turn.cos() * rise.cos(), rise.sin(), turn.sin() * rise.cos())
}

#[test]
fn triangles_wind_the_way_their_normal_points() {
    let mut out = moving(&placed(Look::Fault, 0.3, 1));
    sample().still(&placed(Look::Run, 0., 1), [0.; 3], &slots(), &mut out);
    for t in out.indices.chunks_exact(3) {
        let v = [t[0], t[1], t[2]].map(|i| &out.vertices[i as usize]);
        let p = v.map(|v| Vec3::from(v.pos));
        let n = (p[1] - p[0]).cross(p[2] - p[0]);
        if n.length() < 1e-7 {
            continue;
        }
        // 编号按 12° 一格取整，落在两格交界时差一格是正常的。
        assert!(n.normalize().dot(shown(v[0].normal)) > 0.95);
    }
}

#[test]
fn slanted_normals_never_collide_with_the_six_axes() {
    for (i, n) in NORMALS.iter().enumerate() {
        assert_eq!(turned_normal(Vec3::from(n.map(|v| v as f32))), i as u8);
    }
    for i in 0..360 {
        let a = (i as f32).to_radians();
        for y in [-3., -0.4, 0., 0.4, 3.] {
            let code = turned_normal(Vec3::new(a.cos(), y, a.sin()));
            assert!(code < 6 || (TURNED_FIRST..248).contains(&code));
        }
    }
}

#[test]
fn names_are_listed_once_and_bad_files_are_errors() {
    assert_eq!(textures(&parse(SAMPLE).unwrap()), ["a", "b", "c"]);
    assert!(parse(r#"{"x":{"size":[1,1,1],"groups":[{"solids":[{"tex":{}}]}]}}"#).is_err());
    let Op::Spin { period, .. } = &sample().groups[1].ops[0] else {
        panic!("应是转动")
    };
    assert_eq!(*period, 2.);
}

#[test]
fn far_machines_use_the_coarse_shape_and_cast_no_shadow() {
    let mut crowd = crowd();
    let p = [placed(Look::Run, 0., 0)];
    let near = pose(&mut crowd, &p, &from(AT + Vec3::Z * 6., AT));
    let far = pose(&mut crowd, &p, &from(AT + Vec3::Z * 40., AT));
    let gone = pose(&mut crowd, &p, &from(AT + Vec3::Z * 400., AT));
    let (a, b) = (near.runs[0], far.runs[0]);
    assert_eq!((b.shape, b.casts), (a.shape + 1, 0));
    assert_eq!((a.hidden, a.casts, a.count), (0, 1, 1));
    let size = |i: u32| crowd.shapes()[i as usize].vertices.len();
    assert_eq!(size(b.shape), 24, "一个方盒六张四边形");
    assert!(size(a.shape) > 24);
    assert!(gone.is_empty());
}

#[test]
fn a_machine_behind_the_camera_still_casts_its_shadow() {
    let eye = AT + Vec3::Z * 8.;
    let frame = pose(
        &mut crowd(),
        &[placed(Look::Run, 0., 0)],
        &from(eye, eye + Vec3::Z),
    );
    let run = frame.runs[0];
    assert_eq!((run.hidden, run.casts, run.count), (1, 1, 1));
}

#[test]
fn the_order_print_holds_while_parts_move_and_changes_when_one_leaves() {
    let mut crowd = crowd();
    let view = from(AT + Vec3::Z * 6., AT);
    let two = |t| [placed(Look::Run, t, 0), placed(Look::Fault, t, 1)];
    let a = pose(&mut crowd, &two(0.), &view);
    let b = pose(&mut crowd, &two(0.3), &view);
    assert_eq!(a.order, b.order);
    assert_ne!(a.instances, b.instances);
    let c = pose(&mut crowd, &two(0.3)[..1], &view);
    assert_ne!(a.order, c.order);
}

#[test]
fn an_instance_is_three_rows_then_light() {
    let mut p = placed(Look::Run, 0., 0);
    p.light = [7, 9];
    let frame = pose(&mut crowd(), &[p], &from(AT + Vec3::Z * 6., AT));
    let bytes = frame.instances[0].to_bytes();
    assert_eq!(bytes.len(), PART_BYTES);
    let x = f32::from_le_bytes(bytes[12..16].try_into().unwrap());
    assert!((x - 10.).abs() < 1e-5, "第一行末尾是西边的坐标，实为 {x}");
    assert_eq!(bytes[48..], [7, 9, 0, 0]);
}
