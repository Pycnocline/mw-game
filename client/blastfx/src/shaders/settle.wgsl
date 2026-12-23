// 减去压力的坡度，气流就不会凭空增减，也不穿进方块。
@group(0) @binding(0) var<uniform> s: Step;
@group(0) @binding(1) var wall: texture_3d<f32>;
@group(0) @binding(2) var vel: texture_3d<f32>;
@group(0) @binding(3) var p: texture_3d<f32>;
@group(0) @binding(4) var vel_out: texture_storage_3d<rgba16float, write>;

fn push(c: vec3<i32>, d: vec3<i32>, here: f32) -> f32 {
    let n = c + d;
    if n.y < 0 { return here; }
    if !inside(n) { return 0.; }
    if textureLoad(wall, n, 0).r == 0. { return here; }
    return textureLoad(p, n, 0).r;
}

@compute @workgroup_size(4, 4, 4) fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = vec3<i32>(id);
    var o = vec4(0.);
    if textureLoad(wall, c, 0).r > 0. {
        let here = textureLoad(p, c, 0).r;
        let slope = vec3(
            push(c, vec3(1, 0, 0), here) - push(c, vec3(-1, 0, 0), here),
            push(c, vec3(0, 1, 0), here) - push(c, vec3(0, -1, 0), here),
            push(c, vec3(0, 0, 1), here) - push(c, vec3(0, 0, -1), here));
        let v = textureLoad(vel, c, 0);
        o = vec4(v.xyz - slope * 0.5 / s.main.x, v.w);
    }
    textureStore(vel_out, c, o);
}
