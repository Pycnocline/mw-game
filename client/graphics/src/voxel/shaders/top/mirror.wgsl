// 天空加云的环境贴图，给水面、金属和光滑石头的反光用。横竖怎么排与天空全景相同，
// 一级比一级糊，对应越来越粗糙的面。不含日月圆盘：它们的反光由各材质自己算。
@group(3) @binding(8) var mirror_map: texture_2d<f32>;

// 与 voxel/mirror.rs 的 LEVELS 一致。
const MIRROR_LEVELS = 6.;

// 天边烧红时海面映出的天另乘的颜色：波面大多朝着低空，映的是最红的那一段。
const RUDDY_SEA = vec3(1.15, 0.80, 0.62);

@fragment fn mirror_fs(s: Sky) -> @location(0) vec4<f32> {
    let around = s.ndc.x * 3.14159265;
    let rise = 0.5 - 0.5 * s.ndc.y;
    let up = rise * rise * 1.5707963;
    let dir = vec3(cos(around) * cos(up), sin(up), sin(around) * cos(up));
    var c = sky_toward(dir) * mix(vec3(1.), RUDDY_SEA, burning());
    if on(FX_CLOUDS) {
        let cloud = lit_clouds(g.eye_time.xyz, dir, 10, 2, 0.5);
        c = c * (1. - cloud.a) + cloud.rgb;
    }
    return vec4(c, 1.);
}

// 粗糙度为 `alpha`（0 镜面，1 全散开）的面朝 `dir` 反出来的天空。地平线以下是地面的平均亮度。
fn sky_mirror(dir: vec3<f32>, alpha: f32) -> vec3<f32> {
    if !on(FX_SKY) { return sky_toward(dir); }
    let level = clamp(log2(max(alpha, 0.001) / 0.03), 0., MIRROR_LEVELS - 1.);
    let up = clamp(dir.y, 0., 1.);
    let uv = vec2(atan2(dir.z, dir.x) / 6.2831853 + 0.5, sqrt(asin(up) / 1.5707963));
    let sky = textureSampleLevel(mirror_map, panorama_sampler, uv, level).rgb;
    let blur = 0.02 + 0.6 * alpha;
    return mix(sky_on(vec3(0., -1., 0.)), sky, smoothstep(-blur, blur * 0.2, dir.y));
}
