// 每格流出多少，减去正在胀的。
@group(0) @binding(0) var<uniform> s: Step;
@group(0) @binding(1) var wall: texture_3d<f32>;
@group(0) @binding(2) var vel: texture_3d<f32>;
@group(0) @binding(3) var div_out: texture_storage_3d<r32float, write>;

fn face(c: vec3<i32>, d: vec3<i32>, axis: i32) -> f32 {
    let n = c + d;
    let here = textureLoad(vel, c, 0)[axis];
    // 场的边上敞开，底下不通。
    if n.y < 0 { return 0.; }
    if !inside(n) { return here; }
    if textureLoad(wall, n, 0).r == 0. { return 0.; }
    return 0.5 * (here + textureLoad(vel, n, 0)[axis]);
}

@compute @workgroup_size(4, 4, 4) fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = vec3<i32>(id);
    var o = 0.;
    if textureLoad(wall, c, 0).r > 0. {
        let out = face(c, vec3(1, 0, 0), 0) - face(c, vec3(-1, 0, 0), 0)
            + face(c, vec3(0, 1, 0), 1) - face(c, vec3(0, -1, 0), 1)
            + face(c, vec3(0, 0, 1), 2) - face(c, vec3(0, 0, -1), 2);
        let h = s.main.x;
        o = (out / h - textureLoad(vel, c, 0).w) * h * h;
    }
    textureStore(div_out, c, vec4(o, 0., 0., 0.));
}
