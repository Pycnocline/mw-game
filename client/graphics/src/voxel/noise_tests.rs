//! High tier cloud noise: neighbouring lattice cells must agree on their
//! shared corners, otherwise the clouds break apart along the grid.

use super::pack::BUILTIN_HIGH;
use wgpu::*;

/// Source of one top-level function of the high tier shader.
fn function(name: &str) -> &'static str {
    let start = BUILTIN_HIGH.find(&format!("fn {name}(")).unwrap();
    let end = BUILTIN_HIGH[start..].find("\n}").unwrap();
    &BUILTIN_HIGH[start..start + end + 2]
}

/// Software rasterisers do not reproduce the driver differences, so the
/// guarantee is pinned on the source: corners are integers and the hash never
/// goes through floating point transcendentals.
#[test]
fn corners_are_hashed_from_integers() {
    assert!(function("hash").starts_with("fn hash(c: vec2<i32>)"));
    assert!(!function("hash").contains("sin("));
    assert!(function("vnoise").contains("let i = vec2<i32>(floor(p));"));
}

/// Runs the shader's own `vnoise` just left and right of many cell borders,
/// including negative and far-drifted coordinates.
#[test]
fn noise_is_continuous_across_cell_borders() {
    let Ok(screen) = crate::device::Screen::open(None, [4, 3], true, crate::UpscaleMethod::General)
    else {
        eprintln!("no graphics device, test skipped");
        return;
    };
    let (device, queue) = (&screen.device, &screen.queue);
    const CELLS: u32 = 64;
    const BASES: [i32; 4] = [-20000, -32, 0, 20000];
    let source = format!(
        "{}\n{}\n
@group(0) @binding(0) var<storage, read_write> out: array<f32>;
@compute @workgroup_size(1) fn main() {{
    var bases = array<f32, 4>({});
    for (var b = 0u; b < 4u; b++) {{
        for (var k = 0u; k < {CELLS}u; k++) {{
            let edge = bases[b] + f32(k);
            let y = edge * 0.5 + 0.3;
            let e = max(abs(edge), 1.) * 0.000001;
            let n = b * {CELLS}u + k;
            out[2u * n] = abs(vnoise(vec2(edge - e, y)) - vnoise(vec2(edge + e, y)));
            out[2u * n + 1u] = abs(vnoise(vec2(y, edge - e)) - vnoise(vec2(y, edge + e)));
        }}
    }}
}}",
        function("hash"),
        function("vnoise"),
        BASES.map(|b| format!("{b}.")).join(", "),
    );
    let size = u64::from(CELLS) * BASES.len() as u64 * 2 * 4;
    let buffer = |usage| {
        device.create_buffer(&BufferDescriptor {
            label: None,
            size,
            usage,
            mapped_at_creation: false,
        })
    };
    let out = buffer(BufferUsages::STORAGE | BufferUsages::COPY_SRC);
    let read = buffer(BufferUsages::MAP_READ | BufferUsages::COPY_DST);
    let module = device.create_shader_module(ShaderModuleDescriptor {
        label: None,
        source: ShaderSource::Wgsl(source.into()),
    });
    let pipeline = device.create_compute_pipeline(&ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });
    let bind = device.create_bind_group(&BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[BindGroupEntry {
            binding: 0,
            resource: out.as_entire_binding(),
        }],
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &bind, &[]);
        pass.dispatch_workgroups(1, 1, 1);
    }
    encoder.copy_buffer_to_buffer(&out, 0, &read, 0, size);
    queue.submit([encoder.finish()]);
    read.slice(..).map_async(MapMode::Read, |r| r.unwrap());
    device.poll(PollType::wait_indefinitely()).unwrap();
    let data = read.slice(..).get_mapped_range();
    let jumps: &[f32] = bytemuck::cast_slice(&data);
    let worst = jumps.iter().copied().fold(0., f32::max);
    // The nudge is at most 0.04 of a cell at the far bases (f32 spacing there),
    // where smoothstep still keeps the change tiny.
    assert!(
        worst < 0.01,
        "cloud noise jumps by {worst} at a cell border"
    );
}
