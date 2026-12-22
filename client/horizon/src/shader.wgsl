// 在天空像素上追踪高度场：按缩小层跳过空处，越靠近地面走得越细。
struct Frame {
    inv_eye_proj: mat4x4<f32>,
    eye: vec4<f32>,      // xyz 相机，w 开始追踪的水平距离
    sun: vec4<f32>,      // xyz 指向太阳，w 白天亮度
    field: vec4<f32>,    // xy 高度场原点，z 一格边长，w 最高处
    fog: vec4<f32>,      // x 雾起，y 雾满，z 输出线性颜色
    eye_proj: mat4x4<f32>, // 和上面的逆矩阵一样以相机为原点
    sky_up: vec4<f32>,   // 最高档：天光落在朝上和朝四周的白面上的亮度
    sky_side: vec4<f32>,
    main_light: vec4<f32>,
    detail: vec4<f32>,   // x 画到多远（格），y 追踪停在第几层（越大越粗），z 每像素最多走几步，w 近处方块覆盖到多低
}
@group(0) @binding(4) var sky_mirror: texture_2d<f32>;
@group(0) @binding(5) var sky_sampler: sampler;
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
    let hit = trace(at.xy, vec2<f32>(depth_size()), true);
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
    let size = vec2<f32>(u.sky_up.w, u.sky_side.w);
    // 这里和真方块比深度，不能画进它们管的范围，否则会和脚下的地面叠在一起。
    var hit = trace(at.xy, size, false);
    let reach = u.detail.x * u.field.z;
    // 高度场之外只接着画海面，一直铺到天边。
    if (!hit.found || hit.flat_distance > reach) { hit = open_sea(at.xy, size, reach); }
    if (!hit.found) { discard; }
    let texel = textureLoad(colors, hit.cell, 0);
    let albedo = pow(texel.rgb, vec3<f32>(2.2));
    // 远处一格里坡面和树冠各朝各处，只按侧面打光会黑成一堵墙，这里往朝上偏一半。
    let facing = normalize(hit.normal + vec3<f32>(0.0, 1.0, 0.0));
    let sky = mix(u.sky_side.rgb, u.sky_up.rgb, facing.y);
    var color = albedo * (sky + u.main_light.rgb * max(dot(facing, u.sun.xyz), 0.0));
    // 透明度为零的格子是水面。
    if (texel.a < 0.5 && hit.normal.y > 0.5) { color = sea(color, normalize(hit.at - u.eye.xyz)); }
    let clip = u.eye_proj * vec4<f32>(hit.at - u.eye.xyz, 1.0);
    return Lit(vec4<f32>(color, 1.0), clamp(clip.z / clip.w, 0.0, 0.999999));
}

// 朝下的视线越过高度场：看它出界处是不是海，是就按那个海面高度算交点。
fn open_sea(at: vec2<f32>, size: vec2<f32>, reach: f32) -> Ground {
    let miss = Ground(false, vec2<i32>(0), vec3<f32>(0.0), 0.0, 0.0, vec3<f32>(0.0));
    let dir = view_ray(at, size);
    if (dir.y >= -1e-5) { return miss; }
    let flat_len = max(length(dir.xz), 1e-4);
    let edge = (u.eye.xz + dir.xz / flat_len * reach - u.field.xy) / u.field.z;
    let cell = clamp(vec2<i32>(edge), vec2<i32>(0), vec2<i32>(i32(SIZE) - 1));
    if (textureLoad(colors, cell, 0).a >= 0.5) { return miss; }
    let t = (textureLoad(heights, cell, 0).r - u.eye.y) / dir.y;
    if (t * flat_len < reach * 0.9) { return miss; }
    return Ground(true, cell, vec3<f32>(0.0, 1.0, 0.0), t * flat_len, t, u.eye.xyz + dir * t);
}

// 海面：正看是水色，斜看反天空，太阳在上面拖一道亮斑。
fn sea(deep: vec3<f32>, dir: vec3<f32>) -> vec3<f32> {
    let back = vec3<f32>(dir.x, max(-dir.y, 0.002), dir.z);
    let r = normalize(back);
    let uv = vec2<f32>(atan2(r.z, r.x) / 6.2831853 + 0.5, sqrt(asin(clamp(r.y, 0.0, 1.0)) / 1.5707963));
    let sky = textureSampleLevel(sky_mirror, sky_sampler, uv, 1.0).rgb;
    let fresnel = 0.02 + 0.98 * pow(1.0 - clamp(r.y, 0.0, 1.0), 5.0);
    let glint = u.main_light.rgb * pow(max(dot(r, u.sun.xyz), 0.0), 240.0) * 4.0;
    return mix(deep * 0.45, sky, fresnel) + glint * fresnel;
}

fn view_ray(at: vec2<f32>, size: vec2<f32>) -> vec3<f32> {
    let ndc = vec2<f32>(at.x / size.x * 2.0 - 1.0, 1.0 - at.y / size.y * 2.0);
    let through = u.inv_eye_proj * vec4<f32>(ndc, 0.5, 1.0);
    return normalize(through.xyz / through.w);
}

// 从视线上多远开始追踪：近处的真方块管到水平距离 eye.w、高度 detail.w，先出哪一边就从哪里起。
// `fill` 是只画没有真方块的像素，那里可以补上还没载入的近处。
fn begin(dir: vec3<f32>, flat_len: f32, o: vec2<f32>, d: vec2<f32>, fill: bool) -> f32 {
    var t = u.eye.w / flat_len;
    if (dir.y < 0.0) { t = min(t, max(u.eye.y - u.detail.w, 0.0) / -dir.y); }
    // 起点已经钻进地下，而镜头在地面之上：真方块还没载入，从镜头处找起，免得拿起点那一格顶替。
    let buried = u.eye.y + dir.y * t < ground(o + d * t);
    return select(t, 0.0, fill && buried && u.eye.y > ground(o));
}

fn ground(p: vec2<f32>) -> f32 {
    return textureLoad(heights, clamp(vec2<i32>(floor(p)), vec2<i32>(0), vec2<i32>(i32(SIZE) - 1)), 0).r;
}

fn trace(at: vec2<f32>, size: vec2<f32>, fill: bool) -> Ground {
    let miss = Ground(false, vec2<i32>(0), vec3<f32>(0.0), 0.0, 0.0, vec3<f32>(0.0));
    let dir = view_ray(at, size);
    let flat_len = max(length(dir.xz), 1e-4);
    // 以格为单位的水平起点和方向，避开方向分量恰好为零。
    let o = (u.eye.xz - u.field.xy) / u.field.z;
    var d = dir.xz / u.field.z;
    d = select(d, vec2<f32>(1e-7), abs(d) < vec2<f32>(1e-7));
    let ahead = step(vec2<f32>(0.0), d);
    var t = begin(dir, flat_len, o, d, fill);
    var level = max(4, i32(u.detail.y));
    var side = -1;
    for (var i = 0; i < i32(u.detail.z); i++) {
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
        } else if (level > i32(u.detail.y)) {
            level -= 1;
        } else {
            // 进格子时已经低于顶面就是撞在侧面上，否则落在顶面。
            var normal = vec3<f32>(0.0, 1.0, 0.0);
            // 跨格时多走的一小步会略低于顶面，那不算撞在侧面上，不然平坦的海面上会出一道道亮线。
            let low = y <= top - 0.1;
            if (low && side == 0) { normal = vec3<f32>(-sign(d.x), 0.0, 0.0); }
            if (low && side == 1) { normal = vec3<f32>(0.0, 0.0, -sign(d.y)); }
            if (y > top) { t = max(t, (top - u.eye.y) / dir.y); }
            let first = min(vec2<i32>(cell * width + 0.5 * width), vec2<i32>(i32(SIZE) - 1));
            return Ground(true, first, normal, t * flat_len, t, u.eye.xyz + dir * t);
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
