// 最高档的倒影：表面朝反射方向看见什么。先在画面里找，找不到再取天空和地面。
// 读几何贴图和镜头参数，绑定写在 light.wgsl。

const SEEK_STEPS = 36;
const SEEK_FAR = 48.;     // 最远找多少格
const GRAZE = 1.6;        // 从背后擦过时，相距不超过步长的几倍仍算映到了它
const SEEK_ROUGH = 0.34;  // 比这更粗糙的面倒影糊成一片，不必在画面里找
const SOAKED_RAYS = 2.;   // 湿透的地面一个像素找几条，取平均
const SOAKED_SEEK = 0.75; // 湿透的地面放宽这么多：贴着地看它反光很强，映的是四周的草木，不找就按空旷的天空算，泥地白得像铺了沙
const BRUSHED = 0.18;     // 粗糙面的倒影散开多少。1 是按材质算足，那样几格外就认不出映的是什么
// 会动的模型再收到几成：它们每帧都在换地方，时域累积平均不掉颗粒，散得和墙一样开就成了一团噪点，看不清动作。
const MOVER_SPREAD = 0.12;
// 墙没动，运动信息说历史可信，映像里的人却在动：映着人和人边上的像素只留最近两三帧，
// 不然挥动的胳膊会被抹掉、走过的地方留影子。数值按 upscale/own/resolve.wgsl 的 RIPPLE 那一档定。
const MIRROR_FRESH = 0.54;
// 这个像素对历史的不信任程度，记在打光结果的透明度里，由 motion.wgsl 写进反应遮罩。
var<private> mirror_wary: f32;
// 这个像素是朝上的湿地面到几成，草坪不算。由 light.wgsl 先填好。
var<private> soaked_ground: f32;
const FAINT = 0.002;      // 叶片的倒影占到几成亮度才值得在网格里找，两倍以上才算足
const EARTH = vec3(0.13, 0.12, 0.085); // 没画出来的地面，按草地和泥土的平均颜色算

// 相对相机的一点落在画面哪里；z 是沿视线走了几格。
fn on_screen(p: vec3<f32>) -> vec3<f32> {
    // 抖动过的相机，画面中心方向不垂直于画面，要用画面的法线。
    let out = cross(lens.right.xyz, lens.down.xyz);
    let ahead = dot(p, out) / dot(lens.corner.xyz, out);
    let q = p / max(ahead, 1e-4) - lens.corner.xyz;
    return vec3(dot(q, lens.right.xyz) / dot(lens.right.xyz, lens.right.xyz),
        dot(q, lens.down.xyz) / dot(lens.down.xyz, lens.down.xyz), ahead);
}

// 相对相机的一点在第几个像素。
fn pixel_of(p: vec3<f32>) -> vec2<f32> {
    return floor(on_screen(p).xy * vec2<f32>(textureDimensions(depth_map)) + 0.01);
}

fn depth_at(uv: vec2<f32>) -> f32 {
    let size = vec2<f32>(textureDimensions(depth_map));
    let d = textureLoad(depth_map, vec2<i32>(uv * size), 0);
    return lens.planes.x * lens.planes.y / (lens.planes.y - d * (lens.planes.y - lens.planes.x));
}

// 画面里的一点照亮后有多亮。不再算它自己的倒影。
fn lit_at(uv: vec2<f32>) -> vec3<f32> {
    let p = vec2<i32>(uv * vec2<f32>(textureDimensions(depth_map)));
    let shape = textureLoad(shape_map, p, 0);
    let lit = textureLoad(light_map, p, 0);
    let to = from_eye(uv, textureLoad(depth_map, p, 0));
    let world = to + g.eye_time.xyz;
    let c = albedo(textureLoad(albedo_map, p, 0).rgb);
    let n = unfold(shape.xy);
    // 树冠和直接看它时用同一份散光，不然水洼里的树是黑的。
    let mat = textureLoad(material_map, p, 0);
    if canopied(Skin(c, n, mat.x, mat.y, lit.w)) > 0.5 {
        let ao = shape.z * clumped(to);
        return c * canopy_room(c) * max(received(world, n, lit, ao), leaked_in(c, lit.x) * ao);
    }
    return c * (received(world, n, lit, shape.z) + shining(lit.z));
}

// 从 `from_here` 沿 `dir` 找画面里挡在路上的东西，最远找 `limit` 格：再过去已经被会动的模型挡住了。a 是找到的把握，靠近画面边缘时变小。
// 远处一步跨好几格，会从树冠这类零碎的东西里漏过去，漏掉的像素映出亮天空，成了一片碎点。
// 所以从背后不远处擦过时先记下它，后面没有更准的就用它。近处步子细，漏不过去，不放宽，
// 不然栏杆、电线旁边会拖出一条假影子。
fn seek(from_here: vec3<f32>, dir: vec3<f32>, limit: f32) -> vec4<f32> {
    var low = 0.;
    var high = 0.;
    var in_front = true; // 上一步还在东西前面
    var hiding = 1e6; // 上一步那里的东西有多远
    var grazed = vec3(0.); // 擦过的东西在画面哪里，z 是把握
    for (var k = 0; k < SEEK_STEPS; k++) {
        // 越远步子越大。
        let part = (f32(k) + 0.7) / f32(SEEK_STEPS);
        high = min(0.06 + SEEK_FAR * part * part, limit);
        let s = on_screen(from_here + dir * high);
        if s.z < lens.planes.x || any(s.xy <= vec2(0.)) || any(s.xy >= vec2(1.)) { break; }
        let surface = depth_at(s.xy);
        let behind = s.z > surface;
        if behind && in_front {
            var near = low;
            var far = high;
            for (var j = 0; j < 6; j++) {
                let half = (near + far) * 0.5;
                let q = on_screen(from_here + dir * half);
                if q.z > depth_at(q.xy) { far = half; } else { near = half; }
            }
            let hit = on_screen(from_here + dir * far);
            // 还差得远，说明是从它背后经过，接着找。
            let past = hit.z - depth_at(hit.xy);
            let thick = 0.12 + (far - near) * 2. + hit.z * 0.006;
            let edge = min(min(hit.x, 1. - hit.x), min(hit.y, 1. - hit.y));
            let sure = smoothstep(0., 0.08, edge) * (1. - smoothstep(0.7, 1., far / SEEK_FAR));
            let close = sure * (1. - smoothstep(0., max(high - low - 0.6, 0.) * GRAZE + 1e-4, past - thick));
            if past < thick || close > grazed.z {
                // 画面里会动的模型不算：该不该映出它、映哪一面，由 mover_ahead 说了算。
                let shown = from_eye(hit.xy, textureLoad(depth_map, vec2<i32>(hit.xy * vec2<f32>(textureDimensions(depth_map))), 0));
                if !any_movers() || !on_mover(shown) {
                    if past < thick { return vec4(lit_at(hit.xy), sure); }
                    grazed = vec3(hit.xy, close);
                }
            }
        }
        if high >= limit { break; }
        // 贴着地的射线多半先从近处的花茎、草叶背后走，一直没露过面，后面那片草木就当没碰上，映出一块亮天空。
        // 挡着它的东西一下子退远了，就是换成了后面那片，记下来；一直没换，就先算映着挡它的那样东西。
        if soaked_ground > 0. && behind && (surface > hiding + 1. || grazed.z <= 0.) { grazed = vec3(s.xy, max(grazed.z, 0.9)); }
        hiding = surface;
        in_front = !behind;
        low = high;
    }
    if grazed.z <= 0. { return vec4(0.); }
    return vec4(lit_at(grazed.xy), grazed.z);
}

// 天空和地面在反射方向上的样子。越粗糙，天空和地平线都越模糊。
fn outside(dir: vec3<f32>, rough: f32) -> vec3<f32> {
    let alpha = rough * rough;
    let clear = sky_mirror(normalize(vec3(dir.x, max(dir.y, 0.015), dir.z)), alpha);
    // 正好映着一块蓝天时，整面金属会蓝得像上了漆。磨砂的面掺进一半天光的亮度，不带颜色。
    let gray = vec3(dot(clear, vec3(0.2126, 0.7152, 0.0722)));
    let sky = mix(clear, gray * 1.1, 0.55 * (1. - day.cloud.w) * smoothstep(0.1, 0.2, rough));
    let floor_light = sky_on(vec3(0., 1., 0.)) + day.main_light.rgb * max(g.sun.y, 0.);
    let wide = 0.015 + alpha * 0.9;
    return mix(EARTH * floor_light, sky, smoothstep(-wide, wide, dir.y));
}

// 平面反出来的方向不能钻进面里。
fn above(ray: vec3<f32>, face: vec3<f32>, flat_side: bool) -> vec3<f32> {
    let sunk = 0.03 - dot(ray, face);
    if sunk > 0. && flat_side { return normalize(ray + face * sunk); }
    return ray;
}

// 按粗糙度散开几条射线取平均。light 已乘上照到东西的比例。`room` 是四周大致多亮。
// 磨砂的面一个像素只有几条射线，偶尔有一条碰上灯，那个像素就亮成一颗黄点。灯在磨砂面上的光斑
// 已经由逐盏灯的高光算过，这里碰上特别亮的东西只取到四周的几倍。
fn trace_lobe(s: Skin, face: vec3<f32>, to: vec3<f32>, v: vec3<f32>, flat_side: bool, room: f32) -> Traced {
    // 画面里找到的倒影不散开，光滑的面这边也不散，不然同一盏灯一半清楚一半是光斑。
    // 散开的程度要平缓地变：拉丝金属相邻两行粗糙度差一点，陡了就一行清楚一行全糊。
    let alpha = s.rough * s.rough * BRUSHED * smoothstep(0.1, 0.25, s.rough);
    let pixel = pixel_of(to);
    let start = to + face * (0.01 + length(to) * 0.001);
    let wide = select(alpha, alpha * 0.25, tracing.turn > 0.) + 0.002;
    let rays = select(1., tracing.rays, alpha > 0.004);
    let most = mix(64., 0.04 + 1.5 * room, smoothstep(0.003, 0.012, alpha));
    var sum = Traced(vec3(0.), 0., 0.);
    for (var k = 0.; k < rays; k += 1.) {
        var ray = above(reflect(-v, scattered(s.n, alpha * MOVER_SPREAD, pixel, k)), face, flat_side);
        let seen = mover_ahead(start, ray, wide, tracing.reach);
        if seen.body.t < 0. { ray = above(reflect(-v, scattered(s.n, alpha, pixel, k)), face, flat_side); }
        let one = trace_grid(start, ray, wide, seen);
        sum.light += one.light * min(1., most / max(bright_of(one.light), 1e-4)) / rays;
        sum.found += one.found / rays;
        sum.open += one.open / rays;
    }
    return sum;
}

// `around` 是照到面上的天光与灯光；看不到天的地方，倒影就按它的亮度算。
fn mirrored(s: Skin, face: vec3<f32>, to: vec3<f32>, v: vec3<f32>, lit: vec4<f32>, ao: f32, around: vec3<f32>) -> vec3<f32> {
    var r = reflect(-v, s.n);
    // 凹凸的法线会让反射方向钻进方块里，那里什么也看不见，压回到表面以上。
    let under = 0.03 - dot(r, face);
    if under > 0. && lit.w == 0. { r = normalize(r + face * under); }
    // 积水近乎镜面，环境贴图不够细，云单独算。
    var far = outside(r, s.rough);
    if s.rough < 0.16 && r.y > 0.02 {
        far = mix(reflected_clouds(to + g.eye_time.xyz, r, far), far, smoothstep(0.1, 0.16, s.rough));
    }
    // 屋里四周不是白墙，映出来比照在面上的光暗。
    var seen = mix(around * 0.5, far, lit.x * lit.x * ao);
    let rough_cap = SEEK_ROUGH + SOAKED_SEEK * soaked_ground;
    let sure = 1. - smoothstep(rough_cap * 0.6, rough_cap, s.rough);
    var hit = vec4(0.);
    if sure > 0. {
        let start = to + s.n * (0.01 + length(to) * 0.003);
        var limit = SEEK_FAR * 2.;
        if tracing.steps > 0. && lens.planes.z == 0. {
            let body = mover_ahead(start, r, 0.002, SEEK_FAR).body;
            if body.t >= 0. { limit = body.t; }
        }
        if soaked_ground > 0. && s.rough > SEEK_ROUGH * 0.6 {
            // 水膜填平了细小的坑洼，照原样的法线、只找一条，倒影会碎成一粒粒黑白点。
            let film = normalize(mix(s.n, face, 0.75));
            for (var k = 0.; k < SOAKED_RAYS; k += 1.) {
                let bent = scattered(film, s.rough * s.rough * BRUSHED, pixel_of(to), k);
                let one = seek(start, above(reflect(-v, bent), face, true), limit);
                hit += vec4(one.rgb * one.a, one.a) / SOAKED_RAYS;
            }
            hit = vec4(hit.rgb / max(hit.a, 1e-4), hit.a);
        } else {
            hit = seek(start, r, limit);
        }
    }
    // 画面里没有把握的部分在体素网格和会动的模型里找。画水中倒影时用的是另一台相机，省掉。
    var trust = 1. - smoothstep(tracing.rough * 0.6, tracing.rough, s.rough);
    // 叶片反光极弱，找到了也多半看不出来，不找；湿了或斜着看时反光变强，照样找。砖墙这类实心的面
    // 不省：不找时只能按露天多少来估，暗屋里会偏亮。
    if s.thin > 0. {
        let gloss = glossiness(s, v);
        trust *= smoothstep(FAINT, FAINT * 2., trust * max(gloss.r, max(gloss.g, gloss.b)));
    }
    if tracing.steps > 0. && trust > 0. && hit.a * sure < 0.99 && lens.planes.z == 0. {
        let traced = trace_lobe(s, face, to, v, lit.w == 0., bright_of(around));
        // 一路没有挡住就是真的看得见外面，不管这个面自己照不照得到天。
        let known = trust * (traced.found + traced.open);
        seen = seen * (1. - known) + (traced.light + far * traced.open) * trust;
    }
    // 反光弱到看不出映着什么的面照常累积。
    if mover_brushed {
        let gloss = glossiness(s, v);
        mirror_wary = MIRROR_FRESH * smoothstep(0.03, 0.12, max(gloss.r, max(gloss.g, gloss.b)));
    }
    return mix(seen, hit.rgb, hit.a * sure);
}
