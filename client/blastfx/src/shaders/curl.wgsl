// 旋度，用来把被网格抹掉的小卷补回来。
@group(0) @binding(0) var vel: texture_3d<f32>;
@group(0) @binding(1) var curl_out: texture_storage_3d<rgba16float, write>;

@compute @workgroup_size(4, 4, 4) fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = vec3<i32>(id);
    var o = vec3(0.);
    if all(c > vec3(0)) && all(c < N - 1) {
        let x = vec3(1, 0, 0);
        let y = vec3(0, 1, 0);
        let z = vec3(0, 0, 1);
        let dx = (textureLoad(vel, c + x, 0).xyz - textureLoad(vel, c - x, 0).xyz) * 0.5;
        let dy = (textureLoad(vel, c + y, 0).xyz - textureLoad(vel, c - y, 0).xyz) * 0.5;
        let dz = (textureLoad(vel, c + z, 0).xyz - textureLoad(vel, c - z, 0).xyz) * 0.5;
        o = vec3(dy.z - dz.y, dz.x - dx.z, dx.y - dy.x);
    }
    textureStore(curl_out, c, vec4(o, length(o)));
}
