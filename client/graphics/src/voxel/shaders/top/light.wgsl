// 最高档第二步：按几何贴图给每个像素打一次光，写线性亮度。
@group(1) @binding(0) var albedo_map: texture_2d<f32>;
@group(1) @binding(1) var shape_map: texture_2d<f32>;
@group(1) @binding(2) var light_map: texture_2d<f32>;
@group(1) @binding(3) var material_map: texture_2d<f32>;
@group(1) @binding(4) var depth_map: texture_depth_2d;

// 从相机出发、不带世界坐标的镜头参数：离世界原点很远时也不丢精度。
struct Lens {
    corner: vec4<f32>, // 画面左上角方向，沿视线前进一格时的位移
    right: vec4<f32>,  // 横穿整幅画面的位移
    down: vec4<f32>,
    planes: vec4<f32>, // x 近裁剪面，y 远裁剪面；画水中倒影时 z 是真的视点高出多少，平时为 0
}
@group(0) @binding(1) var<uniform> lens: Lens;

// 像素看到的点，相对相机。
fn from_eye(uv: vec2<f32>, depth: f32) -> vec3<f32> {
    return (lens.corner.xyz + lens.right.xyz * uv.x + lens.down.xyz * uv.y) * ahead_of(depth);
}

// 深度换算成沿视线方向的格数。
fn ahead_of(depth: f32) -> f32 {
    return lens.planes.x * lens.planes.y / (lens.planes.y - depth * (lens.planes.y - lens.planes.x));
}

// 深度取 1：深度测试只放过画了东西的像素。
@vertex fn light_vs(@builtin(vertex_index) k: u32) -> @builtin(position) vec4<f32> {
    return vec4(vec2(f32((k << 1u) & 2u), f32(k & 2u)) * 2. - 1., 1., 1.);
}

// 远处的湿地至少有多粗。
const FAR_WET_ROUGH = 0.7;
// 湿草坪逆光那条亮带有多亮。
const DEW_SHINE = 2.2;
// 叶尖上的水膜映出的那道白光有多亮，以及水膜起伏的坡度。
const DEW_GLEAM = 14.;
const DEW_ROLL = 0.2;
const GLEAM_MOST = 2.6;
// 阴沉沉的白天，露天处的灯显得亮出这么多倍：眼睛适应了四周的暗，按真实比例画灯像没点着。
const LAMP_IN_GLOOM = 6.;
// 晨霭里背阴处的光乘上它：偏冷，雾气四面散来的光也让暗处更亮。
const SHADE_BLUE = vec3(1.55, 1.72, 2.25);
// 阴天逆光的草叶，直射光另乘它。
const REED_RIM = vec3(0.19, 0.40, 0.42);
// 晨霭里直射光另乘的金色。
const DAWN_GOLD = vec3(1.55, 1.36, 0.98);
// 云洞照亮草坡时，草地把这几成日光反到旁边竖着的面上，带着泥和草的暖色。
const SLOPE_BOUNCE = vec3(0.105, 0.095, 0.060);
// 看面前这么多格处晒不晒得到太阳，要躲开这个面自己的影子。
const SLOPE_AHEAD = 1.5;
// 天边烧红时四面都是红霞，背阴处的光乘上它。
const RUDDY_SHADE = vec3(2.0, 1.7, 1.5);
const NIGHT_LEAF = vec3(0.34, 0.42, 0.50); // 月光下草叶的颜色和亮度
const MOON_GLOSS = 0.12; // 月光在干石头上的反光最多加这么亮
// 金色的傍晚，背着太阳的地方沉下去，带一点砖红。
const GOLD_SHADE = vec3(0.86, 0.66, 0.50);
// 太阳低又全阴时，草坪的底色乘上它。
const LAWN_LIFT = vec3(0.9, 1.5, 1.3);

// 太阳低又全阴时光是一片灰黄，透光的草叶看着也发灰；不透光的草坪反过来补一点绿。太阳高的雨天仍是鲜绿。
fn dulled(c: vec3<f32>, thin: f32) -> vec3<f32> {
    let low = day.cloud.w * (1. - smoothstep(0.36, 0.58, g.sun.y)) * greenness(c);
    // 草坪没有透光的亮尖，全靠底色显绿，不补就被灰黄的光染成泥。
    if thin <= 0. { return c * mix(vec3(1.), LAWN_LIFT, low); }
    return mix(c, dot(c, vec3(0.2126, 0.7152, 0.0722)) * vec3(1.05, 0.99, 0.85), 0.6 * low);
}

// 月光下眼睛几乎分不出颜色：透过草叶的月光不再是白天的鲜绿，也不比旁边的地面亮。返回要乘上的倍数。
fn moonlit(c: vec3<f32>) -> vec3<f32> {
    return NIGHT_LEAF * bright_of(c) / max(c, vec3(1e-6));
}

// 草坪和苔藓的面是无数竖着的细叶，湿了也一样：低着看不会像石板那样映出一片天。积水除外。
fn turfy(s: Skin) -> f32 {
    if s.thin > 0. { return 0.; }
    return greenness(s.albedo) * smoothstep(0.45, 0.65, s.rough) * (1. - s.metal);
}

// 湿草坪逆着低太阳看，光穿过挂水的叶尖，整片发亮，被草影一道道切断；太阳高或顺着光时看不见。
fn dewy(v: vec3<f32>) -> f32 {
    let facing = max(-dot(v.xz, g.sun.xz), 0.);
    return DEW_SHINE * facing * facing * (1. - smoothstep(0.3, 0.5, g.sun.y));
}

// 同一条亮带的正中间：叶尖上连成片的水膜像起伏很小的水面，低太阳在正前方映出一条又窄又长的白光。
// 起伏用 `DEW_ROLL` 的坡度算，两侧几度就暗下去。低头看脚下时视线穿进草叶之间，水膜被挡住，光只留在远处。`n` 是水膜大处的朝向。
fn gleaming(v: vec3<f32>, n: vec3<f32>) -> f32 {
    let h = normalize(v + g.sun.xyz);
    let up = max(dot(h, n), 1e-3);
    let spread = DEW_ROLL * DEW_ROLL;
    let tilt = (1. - up * up) / (up * up);
    let bent = pow(1. - max(dot(v, h), 0.), 5.);
    let lobe = exp(-tilt / spread) / (3.14159 * spread * up * up * up * up);
    let skim = pow(1. - abs(v.y), 5.);
    let gleam = DEW_GLEAM * skim * lobe * (0.02 + 0.98 * bent) * 0.25 / max(v.y, 0.12);
    // 远处贴着地面看，算出来的比近处强十几倍，会冲成一片死白，慢慢压到上限。
    return gleam / (1. + gleam / GLEAM_MOST) * (1. - smoothstep(0.3, 0.5, g.sun.y));
}

// 相对相机的一点上水膜厚不厚：草根低的地方存得住水，反光连成片；高出来的地方只挂着水珠，亮带在那里断开。
fn filmed(at: vec3<f32>) -> f32 {
    let eye = floor(g.eye_time.xyz);
    let base = vec3<i32>(eye) + vec3(g.origin.x, 0, g.origin.z) * 4096;
    let local = at + (g.eye_time.xyz - eye);
    let low = puff(base, local, 1, 2) * 0.6 + puff(base, local, 5, 4) * 0.4;
    return mix(0.12, 1.6, smoothstep(0.42, 0.58, low));
}

// 云洞照亮的草坡反到竖着的面 `p` 上的光。只有面前的地真的晒着太阳才有：屋里、载具里、树荫下没有；
// 高到云里，脚下也没有地面能反光。
fn slope_bounce(p: vec3<f32>, face: vec3<f32>, sky: f32) -> vec3<f32> {
    let part = day.cloud.w * (1. - under_clouds()) * sky * sky * (1. - abs(face.y))
        * (1. - smoothstep(CLOUD_LOW - 80., CLOUD_LOW - 20., p.y));
    if part <= 0.01 { return vec3(0.); }
    return day.main_light.rgb * ground_shade(p) * SLOPE_BOUNCE * (part * air_unshaded(p + face * SLOPE_AHEAD));
}

@fragment fn light_fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    sun_pixel = at.xy;
    let p = vec2<i32>(at.xy);
    let uv = at.xy / vec2<f32>(textureDimensions(depth_map));
    let to = from_eye(uv, textureLoad(depth_map, p, 0));
    let shape = textureLoad(shape_map, p, 0);
    let lit = textureLoad(light_map, p, 0);
    let mat = textureLoad(material_map, p, 0);
    let shown = textureLoad(albedo_map, p, 0);
    let code = u32(shown.a * 255. + 0.5);
    let kind = select(0u, code - SOAKED, code > SOAKED && code < LOFTY);
    let face = select(normal_of(select(code, 2u, kind > 0u)), unfold(shape.xy), code >= LOFTY);
    let world = to + g.eye_time.xyz;
    let v = -normalize(to);

    var skin = Skin(albedo(shown.rgb), unfold(shape.xy), mat.x, mat.y, lit.w);
    let standing = turf_pool(kind, to, lit.x);
    if standing.depth > 0. { skin.n = normalize(mix(skin.n, standing.n, smoothstep(0.1, 0.5, standing.depth))); }
    let pool = max(clamp(mat.w * 2. - 1., 0., 1.), standing.depth);
    let sward = turfy(skin);
    let turf = sward * (1. - pool);
    if mat.w > 0. { skin = soaked(skin, max(min(mat.w * 2., 1.), pool), pool); }
    skin.rough = mix(skin.rough, 1., turf);
    // 远处湿台阶的顶面窄得不到一个像素，照旧映出太阳就成了雾里一条条亮线。
    if mat.w > 0. { skin.rough = max(skin.rough, FAR_WET_ROUGH * smoothstep(60., 160., length(to)) * (1. - skin.metal)); }
    skin.albedo = dulled(skin.albedo, skin.thin);
    // 云洞里的草坡被漫开的光照成一片，不是一片片草叶各亮各的。
    if lit.w > 0. { skin.n = normalize(skin.n + vec3(0., 1.6 * day.cloud.w * (1. - under_clouds()), 0.)); }
    let ahead = ahead_of(textureLoad(depth_map, p, 0));
    let traced = indirect_light(at.xy, ahead);
    // 顶点带来的遮蔽只有四级、只管一格；光追算过大处以后它只留一半，近处交给逐像素的。
    var ao = mix(shape.z, sqrt(shape.z), traced.a);
    if lit.w <= 0. { ao = min(ao, contact(to, v, face, ahead, at.xy)); }
    let canopy = canopied(skin);
    if canopy > 0. { ao = mix(ao, max(ao, CANOPY_LEAST) * clumped(to), canopy); }
    let lamps = near_lamps(skin, v, to, face, lit.y, at.xy);
    // 倒影里的屋子按全部灯光算，照到面上的扣掉逐盏算过的那部分。
    // 光追按面的朝向给出天光，凹凸的那点差别按天空的明暗补上。
    let sky = sky_on(skin.n);
    let tilt = clamp(bright_of(sky) / max(bright_of(sky_on(face)), 1e-4), 0.5, 1.5);
    let from_sky = sky * lit.x * lit.x * (1. - traced.a) + traced.rgb * tilt;
    let crown = mix(1., crowned(face, to), canopy);
    let lit_room = surrounding(skin.n, vec4(0., lit.yzw), ao) + from_sky * (ao * crown);
    // 晨霭里直射光是金的，背阴处只剩蓝天照着，偏冷；两边一冷一暖，影子才看得出来。
    let dawn = smoothstep(0.0010, 0.0035, day.haze.x) * day.haze.w * (1. - day.cloud.w) * (1. - day.haze.z) * smoothstep(0.2, 0.4, g.sun.y);
    let room = lit_room * mix(vec3(1.), SHADE_BLUE, dawn) * mix(vec3(1.), RUDDY_SHADE, burning()) * mix(vec3(1.), GOLD_SHADE, golden())
        + slope_bounce(world, face, lit.x) * ao
        + max(leaked_in(skin.albedo, lit.x) - from_sky, vec3(0.)) * (canopy * ao * crown);
    let around = room - (lamp_light(lit.y) - lamps.rest) * ao;
    var mirror = vec3(0.);
    soaked_ground = min(mat.w * 2., 1.) * smoothstep(0.7, 1., face.y) * (1. - turf);
    if canopy < 1. { mirror = mirrored(skin, face, to, v, lit, ao, room); }
    if standing.depth > 0. { mirror = among_reeds(mirror, skin, to, v, standing.reeds, room); }
    var c = material_ambient(skin, v, around, mirror) + cloth_film(kind, skin, v, mat.w) * ao;
    // 天光传不到的地方太阳也照不到，阴影图之外靠它挡住漏光。
    let sun = day.main_light.rgb * smoothstep(0.35, 0.95, lit.x) * mix(1., ao, select(0.25, 0.5, lit.w > 0.)) * shape.a;
    if sun.r + sun.b > 1e-5 && (dot(face, g.sun.xyz) > 0. || lit.w > 0.) {
        let beam = sun * sunlit(shadow_place(world, face), world) * beyond_shadows(to) * ground_shade(world) * sun_tint(world) * mix(vec3(1.), DAWN_GOLD, dawn);
        // 湿的侧面从水里往上看，斜斜映着太阳，白成一条，把灯窗的颜色都盖住了；倒影里除了金属都只留散开的光。
        // 再粗就会带上布料那样的绒毛光。
        var plain = skin;
        if lens.planes.z != 0. { plain.rough = max(plain.rough, 0.86 * (1. - skin.metal)); }
        var direct = material_direct(plain, v, g.sun.xyz, beam);
        // 夜里曝光拉得高，石头上一个光滑的格子映着月亮会比月亮还亮；只有积水和金属才那样闪。
        let dull = (1. - day.haze.w) * (1. - pool) * (1. - skin.metal);
        direct = mix(direct, min(direct, beam * (skin.albedo + MOON_GLOSS)), dull);
        // 草皮上的水洼不单独映出太阳，不然会亮成一块黄斑；迎着太阳的那片亮光由下面和湿草一起算。
        // 镜面反光的峰值极高，漏一点也发白，盖住一半就全部压住。
        let clear = smoothstep(0., 0.5, standing.depth);
        direct = mix(direct, min(direct, beam * skin.albedo / 3.14159), clear);
        // 隔着厚云的太阳是散的，照不出一根根亮黄的草尖，逆光的草只镶一道绿边。
        // 红花、白花、紫花照旧透亮。
        let grassy = smoothstep(0.85, 1., skin.albedo.g / max(max(skin.albedo.r, skin.albedo.b * 1.4), 1e-3));
        let hazy = day.cloud.w * under_clouds() * grassy * smoothstep(0., 0.2, lit.w);
        c += direct * mix(vec3(1.), REED_RIM, hazy) * mix(vec3(1.), moonlit(direct), (1. - day.haze.w) * greenness(skin.albedo) * smoothstep(0., 0.2, lit.w));
        // 贴图上深一点的格子是叶子之间的缝，水少一点。只差一点：每格是同一张贴图，差多了反光带上全是重复的花纹。
        let tips = 0.86 + 0.24 * smoothstep(0.03, 0.13, bright_of(skin.albedo));
        // 水珠映的是云缝里那片天，比直射光白。
        let dew = sward * (1. - pool + standing.depth) * min(mat.w * 2., 1.) * max(face.y, 0.);
        if dew > 0. {
            let glint = bright_of(beam) * vec3(1.22, 1., 0.62) * (gleaming(v, vec3(0., 1., 0.)) * mix(tips * filmed(to), POOL_GLEAM, standing.depth));
            c += (beam * skin.albedo * (dewy(v) / 3.14159) * (1. - pool) + glint) * dew;
        }
    }
    let gloom = 1. + LAMP_IN_GLOOM * day.cloud.w * lit.x * day.sun_light.w;
    c += lamps.light * ao * gloom;
    c += skin.albedo * held_light(world, skin.n, lit.y) * ao;
    // 这一项不跟着提亮：灯自己的框架紧挨着光源，提亮了会和灯窗糊成一片。
    c += lamps.rest * ao * skin_f0(skin) * mat.z * mat.z * LAMP_SHINE;
    c += skin.albedo * shining(lit.z) * sqrt(gloom);
    return vec4(into_sky(c, to / select(1., LOFTY_CLEAR, code == LOFTY)), 1. - mirror_wary);
}
