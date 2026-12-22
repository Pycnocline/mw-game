// 原生 Metal 体素区块着色器：支持天光/方块光与 MetalFX 后向运动矢量。
struct SceneUniforms {
    view_proj: mat4x4<f32>,
    unjittered_vp: mat4x4<f32>,
    prev_unjittered_vp: mat4x4<f32>,
    inv_vp: mat4x4<f32>,
    prev_sky_vp: mat4x4<f32>,
    eye_time: vec4<f32>,
    sun_dir: vec4<f32>,
    sky_zenith: vec4<f32>,
    sky_horizon: vec4<f32>,
}

@group(0) @binding(0) var<uniform> u: SceneUniforms;

struct VoxelIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) light: vec2<f32>,
}

struct VoxelVarying {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) light: vec2<f32>,
    @location(4) curr_clip: vec4<f32>,
    @location(5) prev_clip: vec4<f32>,
}

struct VoxelOut {
    @location(0) color: vec4<f32>,
    @location(1) motion: vec2<f32>,
}

fn clip_to_uv(clip: vec4<f32>) -> vec2<f32> {
    let ndc = clip.xy / max(abs(clip.w), 1e-6);
    return vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
}

@vertex
fn vs_voxel(v: VoxelIn) -> VoxelVarying {
    let rel = vec4<f32>(v.position - u.eye_time.xyz, 1.0);
    let clip = u.view_proj * rel;
    let curr_clip = u.unjittered_vp * vec4<f32>(v.position, 1.0);
    let prev_clip = u.prev_unjittered_vp * vec4<f32>(v.position, 1.0);
    return VoxelVarying(clip, v.position, v.normal, v.color, v.light, curr_clip, prev_clip);
}

@fragment
fn fs_voxel(in: VoxelVarying) -> VoxelOut {
    let n = normalize(in.normal);
    let sun = normalize(u.sun_dir.xyz);
    let diffuse = max(dot(n, sun), 0.0);
    let sky_level = clamp(in.light.x, 0.0, 1.0);
    let block_level = clamp(in.light.y, 0.0, 1.0);
    let day = max(u.sun_dir.w, 0.12);
    let hemi = n.y * 0.5 + 0.5;
    let sky_light = mix(u.sky_horizon.rgb * 0.3, u.sky_zenith.rgb * 0.6 + vec3<f32>(0.25), hemi) * sky_level;
    let sun_light = vec3<f32>(1.0, 0.94, 0.82) * (0.72 * day * diffuse * sky_level);
    let torch_light = vec3<f32>(1.0, 0.78, 0.45) * (block_level * block_level * 1.15);
    let total_light = max(sky_light + sun_light + torch_light, vec3<f32>(0.06));
    let lit = in.color.rgb * total_light;
    let dist = length(in.world - u.eye_time.xyz);
    let fog = clamp(1.0 - exp(-max(dist - 24.0, 0.0) * 0.006), 0.0, 0.8);
    let final_rgb = mix(lit, u.sky_horizon.rgb, fog);
    let mv = clip_to_uv(in.prev_clip) - clip_to_uv(in.curr_clip);
    return VoxelOut(vec4<f32>(final_rgb, in.color.a), mv);
}
