// 保留原始颜色。回查时用当前曝光统一映射各帧，避免曝光变化留下色差。
@group(0) @binding(1) var image: texture_2d<f32>;
@group(0) @binding(2) var depth: texture_depth_2d;
@group(0) @binding(3) var motion: texture_2d<f32>;
@group(0) @binding(4) var mask: texture_2d<f32>;
@group(0) @binding(5) var exposure: texture_2d<f32>;
@group(0) @binding(6) var frames: texture_storage_2d_array<rgba32uint, write>;
@group(0) @binding(7) var<storage, read_write> levels: array<f32>;

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
    let p = id.xy;
    if any(p >= globals.size.xy) { return; }
    let slot = globals.state.w;
    if all(p == vec2u(0)) {
        let e = textureLoad(exposure, vec2i(0), 0).r;
        levels[slot] = select(1.0, clamp(e, 0.001, 64.0), globals.planes.z > 0.5);
    }
    let rgb = clamp(textureLoad(image, p, 0).rgb, vec3f(0.0), vec3f(65504.0));
    let reaction = textureLoad(mask, p, 0).x;
    let z = textureLoad(depth, p, 0);
    let n = globals.planes.x;
    let f = globals.planes.y;
    let distance = select(n * f / (n + (1.0 - z) * (f - n)), 2.0 * f, z >= 1.0);
    let v = textureLoad(motion, p, 0).xy;
    textureStore(frames, p, i32(slot), vec4u(
        pack2x16float(rgb.xy), pack2x16float(vec2f(rgb.z, reaction)),
        pack2x16float(v), bitcast<u32>(distance)));
}
