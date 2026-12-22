// 在天空像素上追踪高度场：按缩小层跳过空处，越靠近地面走得越细。
struct Frame {
    inv_view_proj: mat4x4<f32>,
    eye: vec4<f32>,      // xyz 相机，w 开始追踪的水平距离
    sun: vec4<f32>,      // xyz 指向太阳，w 白天亮度
    field: vec4<f32>,    // xy 高度场原点，z 一格边长，w 最高处
    fog: vec4<f32>,      // x 雾起，y 雾满，z 输出线性颜色
    view_proj: mat4x4<f32>,
    sky_up: vec4<f32>,   // 最高档：天光落在朝上和朝四周的白面上的亮度
    sky_side: vec4<f32>,
    main_light: vec4<f32>,
}
@group(0) @binding(0) var<uniform> u: Frame;
@group(0) @binding(2) var heights: texture_2d<f32>;
@group(0) @binding(3) var colors: texture_2d<f32>;

const SIZE = 1024.0;
const TOP_LEVEL = 10;

@vertex
fn corner(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

struct Ground { found: bool, cell: vec2<i32>, normal: vec3<f32>, flat_distance: f32, distance: f32, at: vec3<f32> }

@fragment
fn far(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    // 近处已经画了东西的像素不动。
    if (depth_at(vec2<i32>(at.xy)) < 1.0) { discard; }
    let hit = trace(at.xy, vec2<f32>(depth_size()));
    if (!hit.found) { discard; }
    return shade(hit);
}

struct Lit {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

// 最高档：画进场景通道并写深度，雾和天空由渲染器接着处理，这里只给不含雾的线性颜色。
@fragment
fn far_top(@builtin(position) at: vec4<f32>) -> Lit {
    let hit = trace(at.xy, vec2<f32>(u.sky_up.w, u.sky_side.w));
    // 高度场的边上留给天空。
    if (!hit.found || hit.flat_distance > SIZE * 0.47 * u.field.z) { discard; }
    let albedo = pow(textureLoad(colors, hit.cell, 0).rgb, vec3<f32>(2.2));
    let sky = select(u.sky_side.rgb * 0.75, u.sky_up.rgb, hit.normal.y > 0.5);
    let sun = u.main_light.rgb * max(dot(hit.normal, u.sun.xyz), 0.0);
    let clip = u.view_proj * vec4<f32>(hit.at, 1.0);
    return Lit(vec4<f32>(albedo * (sky + sun), 1.0), clamp(clip.z / clip.w, 0.0, 0.999999));
}

fn trace(at: vec2<f32>, size: vec2<f32>) -> Ground {
    let miss = Ground(false, vec2<i32>(0), vec3<f32>(0.0), 0.0, 0.0, vec3<f32>(0.0));
    let ndc = vec2<f32>(at.x / size.x * 2.0 - 1.0, 1.0 - at.y / size.y * 2.0);
    let through = u.inv_view_proj * vec4<f32>(ndc, 0.5, 1.0);
    let dir = normalize(through.xyz / through.w - u.eye.xyz);
    let flat_len = max(length(dir.xz), 1e-4);
    // 以格为单位的水平起点和方向，避开方向分量恰好为零。
    let o = (u.eye.xz - u.field.xy) / u.field.z;
    var d = dir.xz / u.field.z;
    d = select(d, vec2<f32>(1e-7), abs(d) < vec2<f32>(1e-7));
    let ahead = step(vec2<f32>(0.0), d);
    var t = u.eye.w / flat_len;
    var level = 4;
    var side = -1;
    for (var i = 0; i < 320; i++) {
        let p = o + d * t;
        if (any(p < vec2<f32>(0.0)) || any(p >= vec2<f32>(SIZE))) { break; }
        let y = u.eye.y + dir.y * t;
        if (dir.y >= 0.0 && y > u.field.w) { break; }
        let width = f32(1 << u32(level));
        let cell = floor(p / width);
        let tx = ((cell + ahead) * width - o) / d;
        let exit = max(min(tx.x, tx.y), t);
        let top = textureLoad(heights, vec2<i32>(cell), level).r;
        if (min(y, u.eye.y + dir.y * exit) > top) {
            side = select(1, 0, tx.x < tx.y);
            t = exit + 0.02;
            level = min(level + 1, TOP_LEVEL);
        } else if (level > 0) {
            level -= 1;
        } else {
            // 进格子时已经低于顶面就是撞在侧面上，否则落在顶面。
            var normal = vec3<f32>(0.0, 1.0, 0.0);
            if (y <= top && side == 0) { normal = vec3<f32>(-sign(d.x), 0.0, 0.0); }
            if (y <= top && side == 1) { normal = vec3<f32>(0.0, 0.0, -sign(d.y)); }
            if (y > top) { t = max(t, (top - u.eye.y) / dir.y); }
            return Ground(true, vec2<i32>(cell), normal, t * flat_len, t, u.eye.xyz + dir * t);
        }
    }
    return miss;
}

fn shade(hit: Ground) -> vec4<f32> {
    let cell = hit.cell;
    let normal = hit.normal;
    let flat_distance = hit.flat_distance;
    let distance = hit.distance;
    let albedo = pow(textureLoad(colors, cell, 0).rgb, vec3<f32>(2.2));
    let day = u.sun.w;
    let sky = mix(vec3<f32>(0.05, 0.07, 0.11), vec3<f32>(0.55, 0.62, 0.74), day);
    let face = select(0.75, 1.0, normal.y > 0.5);
    let sun = vec3<f32>(1.0, 0.93, 0.8) * max(dot(normal, u.sun.xyz), 0.0) * day;
    var color = albedo * (sky * face + sun * smoothstep(0.05, 0.16, u.sun.y));
    color = min(color, vec3<f32>(1.0));
    // 和近处地形同一条雾曲线；靠透明度混进后面已经画好的天空。
    let thick = smoothstep(u.fog.x, u.fog.y, distance);
    let thin = 0.22 * smoothstep(0.15, 1.0, distance / u.fog.y);
    let edge = smoothstep(SIZE * 0.4, SIZE * 0.49, flat_distance / u.field.z);
    let amount = max(max(thick, thin), edge);
    if (u.fog.z < 0.5) { color = pow(color, vec3<f32>(1.0 / 2.2)); }
    return vec4<f32>(color, 1.0 - amount);
}
