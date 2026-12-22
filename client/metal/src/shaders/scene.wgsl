// 原生 Metal 场景着色器：天空背景 + 立方体光照 + MetalFX 屏幕空间后向运动矢量。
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

struct CubeVertex {
    @location(0) corner: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) center: vec3<f32>,
    @location(3) size: vec3<f32>,
    @location(4) color: vec4<f32>,
}

struct CubeVarying {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) curr_clip: vec4<f32>,
    @location(4) prev_clip: vec4<f32>,
}

struct SceneOut {
    @location(0) color: vec4<f32>,
    @location(1) motion: vec2<f32>,
}

fn clip_to_uv(clip: vec4<f32>) -> vec2<f32> {
    let ndc = clip.xy / max(abs(clip.w), 1e-6);
    return vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
}

@vertex
fn vs_cube(v: CubeVertex) -> CubeVarying {
    let world = v.center + v.corner * v.size;
    let rel = vec4<f32>(world - u.eye_time.xyz, 1.0);
    let clip = u.view_proj * rel;
    let curr_clip = u.unjittered_vp * vec4<f32>(world, 1.0);
    let prev_clip = u.prev_unjittered_vp * vec4<f32>(world, 1.0);
    return CubeVarying(clip, world, v.normal, v.color, curr_clip, prev_clip);
}

@fragment
fn fs_cube(in: CubeVarying) -> SceneOut {
    let n = normalize(in.normal);
    let sun = normalize(u.sun_dir.xyz);
    let diffuse = max(dot(n, sun), 0.0);
    let hemi = n.y * 0.5 + 0.5;
    let ambient = mix(u.sky_horizon.rgb * 0.35, u.sky_zenith.rgb * 0.55 + vec3<f32>(0.25), hemi);
    let sun_rgb = vec3<f32>(1.0, 0.94, 0.82) * (0.75 * max(u.sun_dir.w, 0.15));
    var rgb = in.color.rgb * (ambient + sun_rgb * diffuse);
    rgb = mix(rgb, in.color.rgb * 1.4, clamp(in.color.w, 0.0, 1.0));
    let dist = length(in.world - u.eye_time.xyz);
    let fog = clamp(1.0 - exp(-max(dist - 16.0, 0.0) * 0.008), 0.0, 0.85);
    let lit = mix(rgb, u.sky_horizon.rgb, fog);
    let mv = clip_to_uv(in.prev_clip) - clip_to_uv(in.curr_clip);
    return SceneOut(vec4<f32>(lit, 1.0), mv);
}

struct SkyVarying {
    @builtin(position) clip: vec4<f32>,
    @location(0) ray: vec3<f32>,
    @location(1) uv: vec2<f32>,
}

@vertex
fn vs_sky(@builtin(vertex_index) idx: u32) -> SkyVarying {
    let px = f32((idx << 1u) & 2u);
    let py = f32(idx & 2u);
    let ndc = vec2<f32>(px * 2.0 - 1.0, 1.0 - py * 2.0);
    let clip = vec4<f32>(ndc, 0.99999, 1.0);
    let far_world = u.inv_vp * vec4<f32>(ndc, 1.0, 1.0);
    let ray = far_world.xyz / max(abs(far_world.w), 1e-6);
    return SkyVarying(clip, ray, vec2<f32>(px, py));
}

@fragment
fn fs_sky(in: SkyVarying) -> SceneOut {
    let dir = normalize(in.ray);
    let h = pow(clamp(dir.y * 1.35, 0.0, 1.0), 0.65);
    var col = mix(u.sky_horizon.rgb, u.sky_zenith.rgb, h);
    let sun = normalize(u.sun_dir.xyz);
    let align = max(dot(dir, sun), 0.0);
    col += vec3<f32>(0.45, 0.34, 0.18) * pow(align, 14.0) * max(u.sun_dir.w, 0.1);
    col += vec3<f32>(0.9, 0.8, 0.6) * smoothstep(0.996, 0.999, align) * max(u.sun_dir.w, 0.1);
    let prev_clip = u.prev_sky_vp * vec4<f32>(dir, 1.0);
    let mv = clip_to_uv(prev_clip) - in.uv;
    return SceneOut(vec4<f32>(col, 1.0), mv);
}
