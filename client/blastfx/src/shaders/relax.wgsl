// 压力往平衡走一遍。方块里的格子一直是 0，它的那一面不算在通气面数里。
@group(0) @binding(0) var wall: texture_3d<f32>;
@group(0) @binding(1) var div: texture_3d<f32>;
@group(0) @binding(2) var p: texture_3d<f32>;
@group(0) @binding(3) var p_out: texture_storage_3d<r32float, write>;

@compute @workgroup_size(4, 4, 4) fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let c = vec3<i32>(id);
    var o = 0.;
    // 场边上一圈当作敞开，压力恒为零。
    if all(c > vec3(0)) && all(c < N - 1) {
        let sum = textureLoad(p, c + vec3(1, 0, 0), 0).r + textureLoad(p, c - vec3(1, 0, 0), 0).r
            + textureLoad(p, c + vec3(0, 1, 0), 0).r + textureLoad(p, c - vec3(0, 1, 0), 0).r
            + textureLoad(p, c + vec3(0, 0, 1), 0).r + textureLoad(p, c - vec3(0, 0, 1), 0).r;
        o = (sum - textureLoad(div, c, 0).r) * textureLoad(wall, c, 0).r;
    }
    textureStore(p_out, c, vec4(o, 0., 0., 0.));
}
