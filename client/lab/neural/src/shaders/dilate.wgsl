// 每个绘制像素：视线距离，以及 3×3 内最近那一点的运动（绘制像素为单位）。
struct Frame { render: vec2<u32>, display: vec2<u32>, jitter: vec2<f32>, near: f32, far: f32, reset: u32 }
@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var depth: texture_depth_2d;
@group(0) @binding(2) var motion: texture_2d<f32>;
// x、y 为扩张后的运动，z 为本点视线距离。
@group(0) @binding(3) var<storage, read_write> field: array<vec4<f32>>;

fn distance_at(p: vec2<i32>) -> f32 {
    let d = textureLoad(depth, p, 0);
    return frame.near * frame.far / (frame.far - d * (frame.far - frame.near));
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if any(id.xy >= frame.render) { return; }
    let here = vec2<i32>(id.xy);
    var best = 1e30;
    var origin = here;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let p = here + vec2(x, y);
            if any(p < vec2(0)) || any(p >= vec2<i32>(frame.render)) { continue; }
            let d = distance_at(p);
            if d < best {
                best = d;
                origin = p;
            }
        }
    }
    let m = textureLoad(motion, origin, 0).xy * vec2<f32>(frame.render);
    field[id.y * frame.render.x + id.x] = vec4(m, distance_at(here), 0.);
}
