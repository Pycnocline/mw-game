//! 选取与参照实现逐项对照：参照每帧从头剔除、用 `batch` 里的比较排序，再生成批计划。
use super::arena::Slice;
use super::batch::{build_batch_plan, sort_opaque, sort_translucent, BatchPlan, DrawEntry};
use super::chunk_table::{ChunkTable, GpuChunk};
use super::facing::FaceGroups;
use super::select::{mesh_box, Change, Selection};
use glam::{Mat4, Vec3};
use mw_scene::voxel::Frustum;

/// 画一次的全部内容：页、索引个数、基顶点、世界原点。槽位号可以不同，画面由这些决定。
type Drawn = (u32, u32, i32, [f32; 4]);

fn sample(page: u32, n: u32) -> Slice {
    Slice {
        page,
        base_vertex: n * 2,
        vertex_count: 4,
    }
}

struct Rng(u32);

impl Rng {
    fn below(&mut self, n: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 % n
    }
}

struct Rig {
    table: ChunkTable,
    selection: Selection,
    /// 模拟显存里的原点缓冲：只按报告的区间重写。
    origins: Vec<[f32; 4]>,
    serial: u32,
}

impl Rig {
    fn new() -> Self {
        Self {
            table: ChunkTable::default(),
            selection: Selection::default(),
            origins: Vec::new(),
            serial: 0,
        }
    }

    /// `kind`：0 空区块，1 只有不透明，2 只有半透明，3 两者都有。
    fn put(&mut self, key: [i32; 3], kind: u32, page: u32) {
        self.serial += 1;
        let n = self.serial * 6;
        let chunk = GpuChunk {
            revision: u64::from(n),
            opaque: (kind & 1 != 0).then(|| sample(page, n)),
            faces: FaceGroups::whole(1),
            translucent: (kind & 2 != 0).then(|| sample(page / 2, n)),
            ..Default::default()
        };
        self.table.insert(key, chunk);
    }

    fn update(&mut self, view_proj: Mat4, eye: Vec3) -> Change {
        for r in self.table.take_dirty() {
            let len = self.origins.len().max(r.end);
            self.origins.resize(len, [f32::NAN; 4]);
            self.origins[r.clone()].copy_from_slice(&self.table.origins()[r]);
        }
        self.selection.update(&self.table, view_proj, eye, |_| {})
    }

    fn drawn(&self, plan: &BatchPlan) -> Vec<Drawn> {
        let mut out = Vec::new();
        for run in &plan.runs {
            let start = run.first_cmd as usize;
            assert_eq!(start, out.len(), "区间必须首尾相接");
            for c in &plan.cmds[start..start + run.cmd_count as usize] {
                let origin = self.origins[c.first_instance as usize];
                out.push((run.page, c.index_count, c.base_vertex, origin));
            }
        }
        assert_eq!(out.len(), plan.cmds.len());
        out
    }

    /// 与参照逐条对照，并检查合页结果一致。
    fn check(&self, view_proj: Mat4, eye: Vec3) {
        let frustum = Frustum::from_view_proj(view_proj);
        let (mut opaque, mut translucent, mut visible) = (Vec::new(), Vec::new(), 0);
        for key in self.table.keys() {
            let min = key.map(|v| (v * 16) as f32);
            let (low, high) = mesh_box(min);
            if !frustum.intersects_aabb(low, high) {
                continue;
            }
            visible += 1;
            let centre = Vec3::from(min) + Vec3::splat(8.);
            let chunk = self.table.get(key).expect("表项");
            for (part, list) in [
                (&chunk.opaque, &mut opaque),
                (&chunk.translucent, &mut translucent),
            ] {
                if let Some(p) = part {
                    list.push(DrawEntry {
                        key: *key,
                        page: p.page,
                        dist_sq: centre.distance_squared(eye),
                        first_index: 0,
                        index_count: 6,
                        base_vertex: p.base_vertex,
                        slot: 0,
                    });
                }
            }
        }
        assert_eq!(self.selection.len(), visible);
        sort_opaque(&mut opaque);
        sort_translucent(&mut translucent);
        for (entries, plan) in [
            (opaque, &self.selection.opaque),
            (translucent, &self.selection.translucent),
        ] {
            let mut want = BatchPlan::default();
            build_batch_plan(&entries, &mut want);
            assert_eq!(want.runs, plan.runs);
            let want: Vec<Drawn> = entries
                .iter()
                .map(|e| {
                    let o = e.key.map(|v| (v * 16) as f32);
                    let origin = [o[0], o[1], o[2], 0.];
                    (e.page, e.index_count, e.base_vertex as i32, origin)
                })
                .collect();
            assert_eq!(want, self.drawn(plan));
        }
    }
}

fn camera(eye: Vec3, yaw: f32) -> Mat4 {
    let forward = Vec3::new(yaw.sin(), -0.15, -yaw.cos());
    Mat4::perspective_rh(1.1, 1.6, 0.05, 260.) * Mat4::look_to_rh(eye, forward, Vec3::Y)
}

/// 一片中心对称的区块：相机站在正中时有大量等距的区块，考验次级排序。
fn field(rig: &mut Rig, rng: &mut Rng) {
    for z in -8..8 {
        for y in -2..2 {
            for x in -8..8 {
                rig.put([x, y, z], rng.below(4), rng.below(5));
            }
        }
    }
}

#[test]
fn walking_turning_and_streaming_match_the_reference() {
    let (mut rig, mut rng) = (Rig::new(), Rng(0x9e37_79b9));
    field(&mut rig, &mut rng);
    let (mut eye, mut yaw) = (Vec3::ZERO, 0.);
    for step in 0..400 {
        match rng.below(4) {
            // 走路，跨过区块边界。
            0 => eye += Vec3::new(0.7, 0.1, -1.3),
            1 => yaw += 0.03,
            // 前方加载、后方卸载、原地换网格（透明与不透明随机互换）。
            2 => {
                let ahead = (eye.z / 16.) as i32 - 8;
                for _ in 0..6 {
                    let key = [rng.below(16) as i32 - 8, rng.below(4) as i32 - 2, ahead];
                    rig.put(key, rng.below(4), rng.below(5));
                }
                for _ in 0..5 {
                    let n = rng.below(rig.table.len() as u32) as usize;
                    let key = rig.table.keys()[n];
                    assert!(rig.table.remove(&key).is_some());
                }
            }
            _ => {}
        }
        let vp = camera(eye, yaw);
        rig.update(vp, eye);
        rig.check(vp, eye);
        assert_eq!(rig.update(vp, eye), Change::Same, "第 {step} 步重复");
        rig.check(vp, eye);
    }
}

#[test]
fn unchanged_view_is_reused_and_every_change_is_noticed() {
    let (mut rig, mut rng) = (Rig::new(), Rng(7));
    field(&mut rig, &mut rng);
    let (eye, vp) = (Vec3::ZERO, camera(Vec3::ZERO, 0.));
    assert_eq!(rig.update(vp, eye), Change::Rebuilt);
    assert_eq!(rig.update(vp, eye), Change::Same);

    // 极小的转头不改变可见集合，计划照旧可用。
    let turned = camera(eye, 1e-5);
    assert_eq!(rig.update(turned, eye), Change::Same);
    rig.check(turned, eye);

    // 相机挪动后远近变了，即使可见集合相同也要重排。
    let moved = Vec3::new(0.01, 0., 0.);
    assert_eq!(rig.update(camera(moved, 0.), moved), Change::Rebuilt);
    rig.check(camera(moved, 0.), moved);

    // 换网格、卸载、加载。
    rig.update(vp, eye);
    rig.put([0, 0, -2], 3, 4);
    assert_eq!(rig.update(vp, eye), Change::Rebuilt);
    rig.check(vp, eye);
    rig.table.remove(&[0, 0, -2]);
    assert_eq!(rig.update(vp, eye), Change::Rebuilt);
    rig.check(vp, eye);
    rig.put([0, 0, -2], 2, 0);
    assert_eq!(rig.update(vp, eye), Change::Rebuilt);
    rig.check(vp, eye);

    // 全部卸载。
    for key in rig.table.keys().to_vec() {
        rig.table.remove(&key);
    }
    assert!(rig.table.is_empty());
    assert_eq!(rig.update(vp, eye), Change::Rebuilt);
    rig.check(vp, eye);
}

#[test]
fn replacing_keeps_the_slot_and_removal_moves_only_the_last() {
    let mut rig = Rig::new();
    for x in 0..5 {
        rig.put([x, 0, 0], 1, 0);
    }
    assert_eq!(rig.table.take_dirty(), vec![0..5]);
    rig.put([2, 0, 0], 3, 1);
    assert_eq!(rig.table.take_dirty(), vec![], "原位替换不动原点");
    rig.table.remove(&[1, 0, 0]);
    assert_eq!(rig.table.keys()[1], [4, 0, 0]);
    assert_eq!(rig.table.take_dirty(), vec![1..2]);
    rig.table.remove(&[3, 0, 0]);
    assert_eq!(rig.table.take_dirty(), vec![], "删末尾不用补位");
    assert!(rig.table.remove(&[3, 0, 0]).is_none());
}

#[test]
fn distant_changes_are_written_as_separate_ranges() {
    let mut rig = Rig::new();
    for x in 0..500 {
        rig.put([x, 0, 0], 1, 0);
    }
    assert_eq!(rig.table.take_dirty(), vec![0..500]);
    // 卸载改前面的槽位，加载写在末尾；挨得近的 100 和 103 并成一段。
    for x in [5, 100, 103] {
        rig.table.remove(&[x, 0, 0]);
    }
    rig.put([900, 0, 0], 1, 0);
    assert_eq!(rig.table.take_dirty(), vec![5..6, 100..104, 497..498]);
}

#[test]
fn a_mesh_beyond_sixteen_bit_indices_is_split_and_fully_covered() {
    let quads = 40_000;
    let big = |page| Slice {
        page,
        base_vertex: 1000,
        vertex_count: quads * 4,
    };
    let mut rig = Rig::new();
    rig.put([0, 0, -1], 3, 2);
    rig.table.insert(
        [0, 0, -2],
        GpuChunk {
            sheets: Default::default(),
            revision: 1,
            opaque: Some(big(2)),
            faces: FaceGroups::whole(quads),
            translucent: Some(big(1)),
            lamps: Vec::new(),
        },
    );
    rig.update(camera(Vec3::ZERO, 0.), Vec3::ZERO);
    for plan in [&rig.selection.opaque, &rig.selection.translucent] {
        let total: u32 = plan.runs.iter().map(|r| r.cmd_count).sum();
        assert_eq!((plan.cmds.len(), total), (4, 4), "小网格一条，大网格三条");
        let mut next = 1000;
        for c in plan.cmds.iter().filter(|c| c.index_count > 6) {
            assert_eq!((c.first_index, c.base_vertex), (0, next));
            next += c.index_count as i32 / 6 * 4;
        }
        assert_eq!(next, 1000 + quads as i32 * 4);
    }
}
