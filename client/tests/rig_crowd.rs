//! 机器多到要分给几个线程算时，结果和小批小批算的一样。

use glam::{Mat4, Vec3};
use mw_scene::voxel::parts::{PartFrame, PartInstance};
use mw_scene::voxel::rig::crowd::{Crowd, Stand, Viewpoint};
use mw_scene::voxel::rig::{parse, Look, Placed, Slots};
use mw_scene::voxel::Frustum;
use std::collections::BTreeMap;

/// 一格大，绕竖轴每 2 秒一圈的横杆，故障时才有的顶灯。
const SAMPLE: &str = r#"{"mill":{"size":[1,1,1],"groups":[
  {"ops":[{"spin":{"axis":"y","pivot":[8,0,8],"period":2.0}}],
   "solids":[{"box":[2,5,7,14,6,9],"tex":{"all":"a"}}]},
  {"ops":[{"spin":{"axis":"y","pivot":[8,0,8],"period":1.0}}],"when":["fault"],
   "solids":[{"box":[4,12,4,12,16,12],"tex":{"all":"a"}}]}]}}"#;

/// 按形状和用途归堆，每堆里按机器先后。
type Bins = BTreeMap<(u32, u8), Vec<PartInstance>>;

fn gather(crowd: &mut Crowd, lots: &[&[Stand]], view: &Viewpoint) -> Bins {
    let (mut bins, mut frame) = (Bins::new(), PartFrame::default());
    for lot in lots {
        crowd.pose(lot, view, &mut frame);
        for run in &frame.runs {
            for k in 0..run.count {
                let bin = u8::from(k >= run.hidden) + u8::from(k >= run.casts);
                let part = frame.instances[(run.first + k) as usize];
                bins.entry((run.shape, bin)).or_default().push(part);
            }
        }
    }
    bins
}

#[test]
fn a_big_crowd_split_over_threads_matches_the_same_machines_done_in_small_lots() {
    let slots: Slots = [("a".to_string(), 1)].into();
    let mut crowd = Crowd::new(&parse(SAMPLE).unwrap(), &slots);
    let rig = crowd.find("mill").unwrap();
    let all: Vec<Stand> = (0..3500u16)
        .map(|i| {
            let seconds = f32::from(i) * 0.01;
            let placed = Placed {
                at: [f32::from(i % 60), 0., -f32::from(i / 60)],
                turns: (i % 4) as u8,
                tilt: glam::Quat::IDENTITY,
                look: [Look::Run, Look::Idle, Look::Fault][usize::from(i % 3)],
                seconds,
                clock: seconds,
                light: [0, 255],
            };
            let id = u64::from(i);
            Stand { id, rig, placed }
        })
        .collect();
    let (eye, to) = (Vec3::new(30., 15., 12.), Vec3::new(30., 0., -20.));
    let lens = Mat4::perspective_rh(1.2, 1.6, 0.05, 2000.);
    let frustum = Frustum::from_view_proj(lens * Mat4::look_at_rh(eye, to, Vec3::Y));
    let view = Viewpoint { eye, frustum };

    let whole = gather(&mut crowd, &[&all], &view);
    let small: Vec<_> = all.chunks(700).collect();
    assert!(whole.values().map(Vec::len).sum::<usize>() > 3000);
    assert!(
        whole.len() >= 4,
        "远近两档和故障灯都要有：{:?}",
        whole.keys()
    );
    assert!(whole == gather(&mut crowd, &small, &view));
}
