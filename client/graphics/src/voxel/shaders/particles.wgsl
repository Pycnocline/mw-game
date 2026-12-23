// 通用粒子公告板通道：支持方块图集子区域（碎屑）和内置小粒子图集（烟、火花、气泡、水花、尘屑）。
// 光照取粒子所在格的方块光和天空光；运动通道只写反应遮罩，避免超分辨率拖影。
// 前面拼接 frame.wgsl。

@group(0) @binding(1) var tiles_a: texture_2d_array<f32>;
@group(0) @binding(2) var tiles_b: texture_2d_array<f32>;
@group(0) @binding(3) var tiles_sampler: sampler;
@group(0) @binding(4) var sprites: texture_2d_array<f32>;
@group(0) @binding(5) var sprite_sampler: sampler;

struct ParticleIn {
    @location(0) pos_size: vec4<f32>,
    @location(1) uv_rect: vec4<f32>,
    @location(2) color: vec4<f32>,
    @location(3) info: vec4<u32>, // x: kind (0/1 方块图集页, 2 精灵图集), y: layer, z: block<<8 | sky, w: spin_bits
}

struct ParticleOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) world: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) @interpolate(flat) kind: u32,
    @location(4) @interpolate(flat) layer: u32,
    @location(5) @interpolate(flat) light: vec2<f32>,
}

@vertex
fn particle_vs(@builtin(vertex_index) v: u32, i: ParticleIn) -> ParticleOut {
    let corner = vec2(f32(v & 1u), f32(v >> 1u));
    let local = corner * 2. - 1.;
    let spin = bitcast<f32>(i.info.w);
    let cs = cos(spin);
    let sn = sin(spin);
    let rot = vec2(local.x * cs - local.y * sn, local.x * sn + local.y * cs);
    let middle = i.pos_size.xyz;
    let size = i.pos_size.w;
    var toward = middle - g.eye_time.xyz;
    if dot(toward, toward) < 1e-6 { toward = vec3(0., 0., -1.); }
    toward = normalize(toward);
    var side = cross(toward, vec3(0., 1., 0.));
    if dot(side, side) < 1e-4 { side = vec3(1., 0., 0.); }
    side = normalize(side);
    let up = cross(side, toward);
    let world = middle + (side * rot.x + up * rot.y) * size;
    let uv = mix(i.uv_rect.xy, i.uv_rect.zw, corner);
    let block = f32((i.info.z >> 8u) & 255u) / 15.;
    let sky = f32(i.info.z & 255u) / 15.;
    return ParticleOut(on_film(world), uv, world, i.color, i.info.x, i.info.y, vec2(block, sky));
}

fn sample_particle(p: ParticleOut) -> vec4<f32> {
    if p.kind == 2u {
        return textureSampleLevel(sprites, sprite_sampler, p.uv, p.layer, 0.0);
    }
    if p.kind == 1u {
        return textureSampleLevel(tiles_b, tiles_sampler, p.uv, p.layer, 0.0);
    }
    return textureSampleLevel(tiles_a, tiles_sampler, p.uv, p.layer, 0.0);
}

@fragment
fn particle_fs(p: ParticleOut) -> @location(0) vec4<f32> {
    let tex = sample_particle(p);
    let alpha = tex.a * p.color.a;
    if alpha < 0.01 { discard; }
    let block = max(p.light.x, held_level(p.world));
    let lit = mix(0.10, 1.0, max(p.light.y * g.sun.w, block));
    let dist = distance(p.world, g.eye_time.xyz);
    let fog_f = smoothstep(g.range.x, g.range.y, dist);
    let rgb = mix(tex.rgb * p.color.rgb * lit, g.fog.rgb, fog_f);
    return vec4(encode(rgb).rgb, alpha);
}

// 与 rain_mask 一致：时域超分把粒子标成每帧更新，避免残影。
struct Mask {
    @location(0) motion: vec4<f32>,
    @location(1) reactive: vec4<f32>,
}

@fragment
fn particle_mask(p: ParticleOut) -> Mask {
    let tex = sample_particle(p);
    if tex.a * p.color.a < 0.02 { discard; }
    return Mask(vec4(0.), vec4(0.9));
}
