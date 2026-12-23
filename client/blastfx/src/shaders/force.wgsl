// 热气上升、补回小卷、空气阻力。
@group(0) @binding(0) var<uniform> s: Step;
@group(0) @binding(1) var wall: texture_3d<f32>;
@group(0) @binding(2) var vel: texture_3d<f32>;
@group(0) @binding(3) var mat: texture_3d<f32>;
@group(0) @binding(4) var curl: texture_3d<f32>;
@group(0) @binding(5) var vel_out: texture_storage_3d<rgba16float, write>;

fn spin(c: vec3<i32>) -> f32 { return textureLoad(curl, c, 0).w; }

@compute @workgroup_size(4, 4, 4) fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = vec3<i32>(id);
    if textureLoad(wall, c, 0).r == 0. {
        textureStore(vel_out, c, vec4(0.));
        return;
    }
    let was = textureLoad(vel, c, 0);
    let m = textureLoad(mat, c, 0);
    let dt = s.main.y;
    var v = was.xyz;
    v.y += dt * s.rates.z * (m.w - 0.12 * (m.y + m.z));
    if all(c > vec3(0)) && all(c < N - 1) {
        let g = vec3(
            spin(c + vec3(1, 0, 0)) - spin(c - vec3(1, 0, 0)),
            spin(c + vec3(0, 1, 0)) - spin(c - vec3(0, 1, 0)),
            spin(c + vec3(0, 0, 1)) - spin(c - vec3(0, 0, 1)));
        let steep = length(g);
        if steep > 1e-4 {
            let busy = min(m.x + m.y + m.z, 1.);
            v += cross(g / steep, textureLoad(curl, c, 0).xyz) * s.more.x * dt * busy / sqrt(s.main.x);
        }
    }
    v *= exp(-s.more.y * (1. + length(v) * 0.12) * dt);
    textureStore(vel_out, c, vec4(v, was.w));
}
