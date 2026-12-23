//! 把一帧的推演排进命令里。
use crate::pipelines::Pipelines;
use crate::show::Work;
use crate::volumes::{Parts, Volumes};
use crate::CELLS;
use mw_graphics::grid::VoxelGrid;
use wgpu::*;

/// 每步压力来回走几遍，一遍是两次。
const RELAX: usize = 10;
/// 着色器里一组管几格见方。
const GROUP: u32 = 4;

/// 推演的管线和绑定组。
pub struct Sim {
    pipelines: Pipelines,
    bound: Option<Bound>,
}

struct Bound {
    seed: BindGroup,
    curl: BindGroup,
    force: BindGroup,
    spread: BindGroup,
    relax: [BindGroup; 2],
    settle: BindGroup,
    once: BindGroup,
    again: BindGroup,
    shine: BindGroup,
    lamps: BindGroup,
    bricks: BindGroup,
}

fn group(
    device: &Device,
    pipeline: &ComputePipeline,
    entries: &[(u32, BindingResource<'_>)],
) -> BindGroup {
    let entries: Vec<_> = entries
        .iter()
        .map(|(binding, resource)| BindGroupEntry {
            binding: *binding,
            resource: resource.clone(),
        })
        .collect();
    device.create_bind_group(&BindGroupDescriptor {
        label: Some("blast"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &entries,
    })
}

impl Bound {
    fn new(device: &Device, p: &Pipelines, v: &Volumes, parts: &Parts) -> Self {
        let t = BindingResource::TextureView;
        let step = || parts.step.as_entire_binding();
        let smooth = || BindingResource::Sampler(&parts.clamped);
        let [a, b, c] = &v.draft;
        let [p0, p1] = &v.pressure;
        let relax = |from, to| {
            let all = [(0, t(&v.wall)), (1, t(&v.spread)), (2, t(from)), (3, t(to))];
            group(device, &p.relax, &all)
        };
        Self {
            seed: group(
                device,
                &p.seed,
                &[
                    (0, step()),
                    (1, parts.sources.as_entire_binding()),
                    (2, t(&v.wall)),
                    (3, t(&v.vel)),
                    (4, t(&v.mat)),
                    (5, smooth()),
                    (6, t(a)),
                    (7, t(b)),
                ],
            ),
            curl: group(device, &p.curl, &[(0, t(&v.vel)), (1, t(b))]),
            force: group(
                device,
                &p.force,
                &[
                    (0, step()),
                    (1, t(&v.wall)),
                    (2, t(&v.vel)),
                    (3, t(&v.mat)),
                    (4, t(b)),
                    (5, t(a)),
                ],
            ),
            spread: group(
                device,
                &p.spread,
                &[(0, step()), (1, t(&v.wall)), (2, t(a)), (3, t(&v.spread))],
            ),
            relax: [relax(p0, p1), relax(p1, p0)],
            settle: group(
                device,
                &p.settle,
                &[
                    (0, step()),
                    (1, t(&v.wall)),
                    (2, t(a)),
                    (3, t(p0)),
                    (4, t(b)),
                ],
            ),
            once: group(
                device,
                &p.once,
                &[
                    (0, step()),
                    (1, t(&v.wall)),
                    (2, t(b)),
                    (3, t(&v.mat)),
                    (4, smooth()),
                    (6, t(c)),
                ],
            ),
            again: group(
                device,
                &p.again,
                &[
                    (0, step()),
                    (1, t(&v.wall)),
                    (2, t(b)),
                    (3, t(&v.mat)),
                    (4, smooth()),
                    (5, t(c)),
                    (6, t(a)),
                    (7, t(&v.vel)),
                ],
            ),
            shine: group(
                device,
                &p.shine,
                &[
                    (0, step()),
                    (1, t(&v.mat)),
                    (2, smooth()),
                    (3, t(&v.light)),
                    (5, parts.lamps.as_entire_binding()),
                ],
            ),
            lamps: group(
                device,
                &p.lamps,
                &[(0, step()), (5, parts.lamps.as_entire_binding())],
            ),
            bricks: group(device, &p.bricks, &[(1, t(&v.mat)), (4, t(&v.coarse))]),
        }
    }
}

fn copy(encoder: &mut CommandEncoder, from: &TextureView, to: &TextureView) {
    let size = from.texture().size();
    let (from, to) = (from.texture(), to.texture());
    encoder.copy_texture_to_texture(from.as_image_copy(), to.as_image_copy(), size);
}

/// 跑一步，格子是场的几分之一。
fn run(pass: &mut ComputePass<'_>, pipeline: &ComputePipeline, bound: &BindGroup, shrink: u32) {
    let [x, y, z] = CELLS.map(|n| (n / shrink).div_ceil(GROUP));
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, bound, &[]);
    pass.dispatch_workgroups(x, y, z);
}

impl Sim {
    /// 编好管线。
    pub fn new(device: &Device) -> Self {
        Self {
            pipelines: Pipelines::new(device),
            bound: None,
        }
    }

    /// 场重建了，绑定组下次重做。
    pub fn forget(&mut self) {
        self.bound = None;
    }

    /// 算这一帧欠的几步，再更新光。
    pub fn record(
        &mut self,
        (device, queue): (&Device, &Queue),
        encoder: &mut CommandEncoder,
        (v, parts): (&Volumes, &Parts),
        grid: &VoxelGrid,
        work: &Work,
    ) {
        let Some(step) = work.step else { return };
        if work.steps == 0 && !work.seed {
            return;
        }
        queue.write_buffer(&parts.step, 0, bytemuck::bytes_of(&step));
        queue.write_buffer(&parts.sources, 0, bytemuck::cast_slice(&work.sources));
        let p = &self.pipelines;
        let b = self
            .bound
            .get_or_insert_with(|| Bound::new(device, p, v, parts));
        let wall = group(
            device,
            &p.wall,
            &[
                (0, parts.step.as_entire_binding()),
                (1, grid.slots().as_entire_binding()),
                (2, grid.cells().as_entire_binding()),
                (3, BindingResource::TextureView(&v.wall)),
            ],
        );
        let begin = ComputePassDescriptor {
            label: Some("blast"),
            timestamp_writes: None,
        };
        let mut pass = encoder.begin_compute_pass(&begin);
        run(&mut pass, &p.wall, &wall, 1);
        if work.seed {
            run(&mut pass, &p.seed, &b.seed, 1);
            drop(pass);
            copy(encoder, &v.draft[0], &v.vel);
            copy(encoder, &v.draft[1], &v.mat);
            pass = encoder.begin_compute_pass(&begin);
        }
        for _ in 0..work.steps {
            run(&mut pass, &p.curl, &b.curl, 1);
            run(&mut pass, &p.force, &b.force, 1);
            run(&mut pass, &p.spread, &b.spread, 1);
            for _ in 0..RELAX {
                run(&mut pass, &p.relax, &b.relax[0], 1);
                run(&mut pass, &p.relax, &b.relax[1], 1);
            }
            run(&mut pass, &p.settle, &b.settle, 1);
            run(&mut pass, &p.once, &b.once, 1);
            run(&mut pass, &p.again, &b.again, 1);
            drop(pass);
            copy(encoder, &v.draft[0], &v.mat);
            pass = encoder.begin_compute_pass(&begin);
        }
        run(&mut pass, &p.shine, &b.shine, 2);
        pass.set_pipeline(&p.lamps);
        pass.set_bind_group(0, &b.lamps, &[]);
        pass.dispatch_workgroups(1, 1, 1);
        run(&mut pass, &p.bricks, &b.bricks, 4);
    }
}
