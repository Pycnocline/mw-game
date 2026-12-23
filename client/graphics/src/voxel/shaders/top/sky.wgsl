// 最高档的天空：大气全景、日月、星空，以及物体和眼睛之间的空气。全部是线性亮度。
// 要天空颜色的地方（雾、倒影、环境光）都从这里取，不要另配颜色。
@group(0) @binding(2) var<uniform> day: Daylight;
@group(0) @binding(3) var panorama: texture_2d<f32>;
@group(0) @binding(4) var panorama_sampler: sampler;

// 夜里天空的颜色，亮度为 1。
const NIGHT_BLUE = vec3(0.52, 0.98, 2.6);

// 天光落在朝 n 的白面上的亮度。
fn sky_on(n: vec3<f32>) -> vec3<f32> {
    var c = day.sky[0].rgb + day.sky[1].rgb * n.y + day.sky[2].rgb * n.z + day.sky[3].rgb * n.x;
    c += day.sky[4].rgb * n.x * n.y + day.sky[5].rgb * n.y * n.z + day.sky[6].rgb * (3. * n.z * n.z - 1.);
    c += day.sky[7].rgb * n.x * n.z + day.sky[8].rgb * (n.x * n.x - n.y * n.y);
    return max(c, vec3(0.));
}

// 某个方向的天空，不含日月圆盘、星星和云。地平线以下沿用地平线的颜色。
fn sky_toward(dir: vec3<f32>) -> vec3<f32> {
    let up = clamp(dir.y, 0., 1.);
    if !on(FX_SKY) { return to_linear(mix(g.horizon.rgb, g.zenith.rgb, sqrt(up))) * 0.8; }
    let uv = vec2(atan2(dir.z, dir.x) / 6.2831853 + 0.5, sqrt(asin(up) / 1.5707963));
    let real = textureSampleLevel(panorama, panorama_sampler, uv, 0.).rgb;
    // 色调曲线会冲淡颜色，这里先补浓一些，不改亮度。
    let level = dot(real, vec3(0.2126, 0.7152, 0.0722));
    var open = max(mix(vec3(level), real, day.weather.w), vec3(0.)) * day.blush.rgb;
    // 太阳沉下去以后眼睛看暗处偏蓝，天边不留棕红，也不泛灰绿。
    let cool = 1. - smoothstep(-0.13, -0.02, day.sun.y);
    // 刚入夜时眼睛还没全暗下来，天比深夜亮。
    open = mix(open, level * NIGHT_BLUE, 0.85 * cool) * mix(1., 0.8, cool) * (1. + (0.9 + 1.2 * exp(-up / 0.10)) * cool * smoothstep(-0.30, -0.12, day.sun.y));
    // 只压高处；天边那片金黄照旧。
    open *= mix(vec3(1.), DUSK_SLATE, golden() * smoothstep(0.04, 0.26, up));
    let grey = sky_on(vec3(0., 1., 0.)) * (1.0 + 0.45 * up);
    return mix(open, grey, 0.96 * day.cloud.w);
}

// 主画面的背景天空。飞到高处往下看，脚下隔着厚厚一层空气，越往下越蓝，不再是一整片地平线的灰白。
fn sky_behind(dir: vec3<f32>) -> vec3<f32> {
    return sky_toward(vec3(dir.x, max(dir.y, -0.7 * dir.y * aloft(g.eye_time.y)), dir.z));
}

// 天边烧红到几成，阴天没有。
fn burning() -> f32 { return (1. - smoothstep(0.5, 0.95, day.blush.g)) * (1. - day.cloud.w); }

// 晴朗干净的傍晚和清早，太阳低低照成金色的程度。
fn golden() -> f32 {
    return (1. - smoothstep(0.12, 0.40, g.sun.y)) * smoothstep(0., 0.05, g.sun.y) * day.sun_light.w * (1. - day.cloud.w) * smoothstep(0.5, 0.95, day.blush.g);
}

// 金色傍晚薄云的亮度，偏黄：不压蓝就会和背后的天混成粉紫。
const SHEET_GOLD = vec3(0.58, 0.60, 0.20);
// 金色傍晚的天空乘上它，压住霞光混出来的紫，蓝天显得灰一点、冷一点。
const DUSK_SLATE = vec3(0.62, 0.84, 0.86);
// 金色傍晚的远山亮度是背后天空的几成。
const FAR_RIDGE = 0.32;

// 高处的薄云比积云亮几成。金色的傍晚压暗，让积云的金边做主；天边烧红时它才是主角，更亮更橙。
fn sheet_light() -> vec3<f32> {
    let low = (1. - smoothstep(0.12, 0.40, g.sun.y)) * day.sun_light.w;
    let red = 1. - smoothstep(0.5, 0.95, day.blush.g);
    return mix(vec3(1.), mix(SHEET_GOLD, vec3(1.25, 1.36, 1.05), red), low);
}

// 太阳周围那圈光比照到地面的更黄。
const SUN_GOLD = vec3(1., 1.18, 0.9);

// 圆盘的边缘按像素大小抹匀。
fn disc(dir: vec3<f32>, body: vec4<f32>) -> f32 {
    // 夹角很小时 dot 的精度不够，用叉积。
    let away = length(cross(dir, body.xyz));
    let edge = max(fwidth(away), 1e-5);
    return select(0., clamp((body.w - away) / edge + 0.5, 0., 1.), dot(dir, body.xyz) > 0.);
}

fn moon_face(dir: vec3<f32>) -> f32 {
    let right = normalize(cross(vec3(0., 1., 0.), day.moon.xyz));
    let up = cross(day.moon.xyz, right);
    let p = vec2(dot(dir, right), dot(dir, up)) / day.moon.w;
    // 几块月海，边界用两层正弦揉碎。
    let q = p * 2.1 + 0.35 * sin(p.yx * 5.3 + vec2(1.1, 0.4));
    let seas = smoothstep(0.15, 0.75, sin(q.x * 1.7 + 0.8) * cos(q.y * 1.9 - 0.5) + 0.25 * sin(q.x * 5. + q.y * 3.));
    let out = sqrt(max(1. - dot(p, p), 0.));
    // 把月亮当成球，看太阳照到哪一面；照不到的地方只剩一点灰光。
    let turn = 6.2831853 * day.blush.w;
    let lit = smoothstep(-0.02, 0.22, dot(vec3(p, out), vec3(sin(turn) * vec2(0.85, -0.53), -cos(turn))));
    return (1. - 0.42 * seas) * (0.45 + 0.55 * out) * mix(0.006, 1., lit);
}

// 月亮亮着几成，满月为 1。
fn moon_full() -> f32 { return 0.5 - 0.5 * cos(6.2831853 * day.blush.w); }

// 星星按方向落在立方体的格子里，每格至多一颗，亮度相差很大。
fn stars(dir: vec3<f32>) -> vec3<f32> {
    let a = abs(dir);
    var p = dir.yz / dir.x;
    var side = select(1, 0, dir.x > 0.);
    if a.y >= a.x && a.y >= a.z { p = dir.xz / dir.y; side = select(3, 2, dir.y > 0.); }
    else if a.z >= a.x { p = dir.xy / dir.z; side = select(5, 4, dir.z > 0.); }
    let grid = p * 60.;
    let pixel = max(length(fwidth(dir)) * 60., 1e-4);
    let cell = vec2<i32>(floor(grid));
    let id = cell + vec2(side * 977, side * 331);
    if cell_hash(id) > 0.2 { return vec3(0.); }
    let at = vec2(cell_hash(id + vec2(71, 13)), cell_hash(id + vec2(17, 97))) * 0.7 + 0.15;
    let far = length(fract(grid) - at);
    let rank = cell_hash(id + vec2(53, 41));
    let bright = 0.008 + 0.16 * pow(rank, 8.);
    let twinkle = 1. + 0.25 * sin(g.eye_time.w * (2. + 3. * rank) + rank * 40.);
    // 星点约一个半像素宽，换分辨率时大小不变。
    let spot = exp(-far * far / (pixel * pixel * 0.7));
    let tint = mix(vec3(1., 0.82, 0.62), vec3(0.72, 0.84, 1.), cell_hash(id + vec2(29, 83)));
    return tint * bright * twinkle * spot;
}

// 画面上 `uv` 处的云，rgb 已乘覆盖率。同 `cloud_layer`，但位置由调用者给：从世界坐标反推，
// 离原点几百格就会差出好几个像素。
fn cloud_seen_at(uv: vec2<f32>) -> vec4<f32> {
    if !on(FX_CLOUDS) { return vec4(0.); }
    let texel = 0.5 / vec2<f32>(textureDimensions(cloud_sheet));
    return 0.25 * (textureSampleLevel(cloud_sheet, cloud_clamp, uv + texel, 0.)
        + textureSampleLevel(cloud_sheet, cloud_clamp, uv + texel * vec2(-1., 1.), 0.)
        + textureSampleLevel(cloud_sheet, cloud_clamp, uv + texel * vec2(1., -1.), 0.)
        + textureSampleLevel(cloud_sheet, cloud_clamp, uv - texel, 0.));
}

fn cloud_over(uv: vec2<f32>, back: vec3<f32>) -> vec3<f32> {
    let s = cloud_seen_at(uv);
    return back * (1. - s.a) + s.rgb;
}

// 加载范围的边缘融进天空。眼睛和物体之间的雾在最后统一加，见 air.wgsl。
fn into_sky(c: vec3<f32>, to: vec3<f32>) -> vec3<f32> {
    let d = length(to);
    let amount = smoothstep(g.range.x, g.range.y, d);
    if amount <= 0. { return c; }
    let dir = to / d;
    // 融进同一个像素上带云的天空，云不会被地形的轮廓切出台阶。云图是主画面的，
    // 画水中倒影时方向对不上，改取环境贴图。
    if lens.planes.z != 0. { return mix(c, sky_mirror(normalize(vec3(dir.x, max(dir.y, 0.03), dir.z)), 0.), amount); }
    // 先融进没有云的天色，快消失时才换成带云的，不然背后的云会从半透明的山里透出来。镜头在云里
    // 或云上时，地面前面的云最后统一盖上，见 air_clouds.wgsl 的 cloud_between，这里不能再算一遍。
    // 金色的傍晚远山是暗金的剪影，比背后的天暗，到最远处才化进天里。
    let bare = sky_behind(dir);
    return mix(c, mix(bare * mix(1., FAR_RIDGE, golden()), cloud_over(on_screen(to).xy, bare), smoothstep(0.88, 1., amount) * (1. - aloft(g.eye_time.y))), amount);
}

@fragment fn heavens_fs(s: Sky) -> @location(0) vec4<f32> {
    let far = g.inv_eye_proj * vec4(s.ndc, 1., 1.);
    let dir = normalize(far.xyz / far.w);
    var c = sky_behind(dir);
    let shown = smoothstep(-0.004, 0.004, dir.y) * (1. - smoothstep(0.1, 0.6, day.cloud.w));
    let moon = disc(dir, day.moon);
    // 星星在月亮后面，也被地平线的霭挡住；月亮升高后天空发亮，只剩最亮的几颗。
    let outshone = 1. - 0.85 * smoothstep(0.05, 0.3, day.moon.y);
    c += stars(dir) * outshone * day.moon_light.w * shown * (1. - moon) * smoothstep(0.0, 0.25, dir.y);
    // 白天也看得见淡淡的月亮。
    c += vec3(0.055, 0.066, 0.082) * moon_face(dir) * moon * shown * mix(0.25, 1., day.moon_light.w);
    // 月光被高处的薄云和水汽散开，月亮周围有一圈柔光；离得越远越淡。
    let apart = length(dir - day.moon.xyz);
    let halo = 0.026 * exp(-apart / 0.035) + 0.009 * exp(-apart / 0.16);
    c += vec3(0.62, 0.78, 1.) * halo * day.moon_light.w * shown * mix(0.5, 1., moon_full());
    let cloud = cloud_seen_at(s.ndc * vec2(0.5, -0.5) + 0.5);
    // 圆盘越低越红，颜色与照到地面的光一致；真实亮度太高，压到够发出光晕为止。
    // 圆盘比云亮几十倍，云薄薄一层就要把它遮暗，不然像贴在云前面。
    let tint = day.main_light.rgb / max(max(day.main_light.r, day.main_light.g), 1e-4);
    let pierced = pow(1. - cloud.a, 2.);
    c += tint * disc(dir, day.sun) * shown * 30. * day.sun_light.w * pierced;
    // 太阳贴近地平线时光穿过厚厚一层尘，周围晕开一圈：贴着圆盘的最亮，盖住圆盘的硬边。
    let near_sun = length(dir - day.sun.xyz);
    let aureole = 9. * exp(-max(near_sun - day.sun.w, 0.) / 0.008) + 2.6 * exp(-near_sun / 0.03) + 0.5 * exp(-near_sun / 0.10);
    c += tint * mix(vec3(1.), mix(SUN_GOLD, vec3(1., 0.95, 0.55), burning()), day.sun_light.w) * aureole * shown * day.sun_light.w * mix(pierced, 1., 0.4) * (1. - smoothstep(0.1, 0.45, day.sun.y));
    return vec4(c * (1. - cloud.a) + cloud.rgb, 1.);
}
