// 每帧把波谱合成四张可平铺的坡度图，连同各级缩小图。缩小图不是由大图平均来的，
// 而是直接少加短波，所以每一级丢掉多少起伏都有准数，见 voxel/waves.rs 的 `lost`。
const LAYERS = 4u;
const PER_LAYER = 64u;

// 一列波：xy 一张图里有几个整周期，z 坡度幅度，w 这一刻的相位。
@group(0) @binding(0) var<storage, read> waves: array<vec4<f32>>;
@group(0) @binding(1) var sheet: texture_storage_2d_array<rgba16float, write>;

@compute @workgroup_size(8, 8, 4)
fn sum_waves(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(sheet).x;
    if any(id.xy >= vec2(size)) || id.z >= LAYERS { return; }
    let turn = 6.2831853;
    let at = (vec2<f32>(id.xy) + 0.5) / f32(size);
    var slope = vec2(0.);
    var height = 0.;
    for (var k = 0u; k < PER_LAYER; k++) {
        let w = waves[id.z * PER_LAYER + k];
        let n = length(w.xy);
        // 与 voxel/waves.rs 的 `kept` 相同。
        let blur = 0.5 * turn * n / f32(size);
        let amount = w.z * exp(-0.5 * blur * blur);
        let phase = turn * fract(dot(w.xy, at)) + w.w;
        slope += w.xy / n * amount * cos(phase);
        height += amount / (turn * n) * sin(phase);
    }
    // z 是高度，以一张图的边长为单位。
    textureStore(sheet, id.xy, id.z, vec4(slope, height, 0.));
}
