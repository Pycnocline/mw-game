// 有厚度的透明体（冰）：表面反光，里面按厚度吸光、散光，折射看后面的东西。
const INTO_ICE = 0.7634; // 1 / 1.31
const ICE_MIRROR = 0.018;
const MOST_SHIFT = 0.045;  // 折射最多把后面的东西挪开画面的几成
const ICE_DEEP = 3.5;      // 冰再厚，颜色也只深到这么多格
const ICE_STEPS = 96;     // 在画面里找倒影走几步
const ICE_ROUGH = 0.075; // 冰面反出的太阳有多散，α

// 透过后剩下的，和自己发出的，都是线性亮度。
struct Slab {
    add: vec3<f32>,
    left: vec3<f32>,
}

// 冰面不会绝对平：融化又冻上，留下缓缓的起伏。`a`、`b` 是沿面的两个方向。
// `facing` 是正对着看的程度：擦着面看时一点起伏就把倒影折成几道，要收住。
fn ice_waves(p: vec3<f32>, n: vec3<f32>, away: f32, facing: f32) -> vec3<f32> {
    let a = normalize(select(vec3(1., 0., 0.) - n * n.x, vec3(n.z, 0., -n.x), abs(n.y) < 0.5));
    let b = cross(a, n);
    let q = vec2(dot(p, a), dot(p, b));
    let e = 0.06;
    var lean = vec2(0.);
    for (var k = 0; k < 2; k++) {
        let f = select(4.3, 1.1, k == 0);
        let high = select(0.0035, 0.02, k == 0) * (1. - smoothstep(12., 60., away));
        let here = smooth_noise(q * f);
        lean += (vec2(smooth_noise((q + vec2(e, 0.)) * f), smooth_noise((q + vec2(0., e)) * f)) - here) / e * high;
    }
    lean *= min(facing * 2.5, 1.);
    return normalize(n - a * lean.x - b * lean.y);
}

// 太阳或月亮在冰面上的亮斑。
fn ice_glint(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>) -> f32 {
    let nl = dot(n, l);
    if nl <= 0. { return 0.; }
    let h = normalize(v + l);
    let a2 = ICE_ROUGH * ICE_ROUGH;
    let nh = max(dot(n, h), 0.);
    let q = nh * nh * (a2 - 1.) + 1.;
    let m = 1. - max(dot(v, h), 0.);
    return (ICE_MIRROR + (1. - ICE_MIRROR) * m * m * m * m * m) * a2 / (q * q) * 0.25 / max(max(nl, dot(n, v)), 0.1);
}

// 透过冰看到的后面。`leave` 是光从冰里出来的地方，`on_far` 是离开冰以后沿原方向还有多远，
// `keep` 是正对着看的程度：擦着面看时算出的偏移很大，画面里又没有那么远的内容，收回来。
fn through_ice(i: Thick, leave: vec3<f32>, on_far: f32, dir: vec3<f32>, blur: f32, keep: f32) -> vec3<f32> {
    let size = vec2<f32>(textureDimensions(behind_depth));
    let own = i.clip.xy / size;
    let moved = g.eye_proj * vec4(leave + dir * on_far, 1.);
    var shift = vec2(0.);
    if moved.w > 0. {
        shift = vec2(moved.x, -moved.y) / moved.w * 0.5 + 0.5 - own;
        // 越靠近画面边缘挪得越少，不去取画面外的东西。
        let room = select(own, 1. - own, shift > vec2(0.));
        shift *= keep * MOST_SHIFT / (MOST_SHIFT + length(shift));
        shift *= room / (room + abs(shift) + 1e-5);
    }
    // 挪到挡在冰前面的东西上时，少挪一些再试。
    for (var k = 0; k < 3; k++) {
        if ahead_of(textureLoad(behind_depth, vec2<i32>((own + shift) * size), 0)) >= ahead_of(i.clip.z) { break; }
        shift = select(shift * 0.5, vec2(0.), k == 2);
    }
    let half_texel = 0.5 / size;
    let uv = clamp(own + shift, half_texel, 1. - half_texel);
    return textureSampleLevel(behind_color, wave_sampler, uv, log2(max(blur * size.x, 1.))).rgb;
}

fn ice_body(i: Thick, shown: vec4<f32>, medium: vec4<f32>, mark: vec2<f32>, x: vec4<f32>, y: vec4<f32>) -> Slab {
    let first_exit = mark.x;
    let far = length(i.near);
    let dir = i.near / far;
    let world = i.near + g.eye_time.xyz;
    // 花纹在冰自己的空间里算，转回来再打光。
    let turn = mat3x3(space.now[0].xyz, space.now[1].xyz, space.now[2].xyz);
    let own_normal = i.normal * turn;
    let ahead = ahead_of(i.clip.z);
    let stretch = far / ahead;
    let c = max(-dot(dir, i.normal), 0.03);
    // 只看离得多远、斜到什么程度，原地转头时不变。
    let pixel = far * length(lens.down.xyz) / f32(textureDimensions(behind_color).y) / c;
    let texel = texel_of(i.own, own_normal, f32(textureDimensions(details).x >> u32(drawn_level(i.tile))), pixel);
    // 先取出成普通 vec3，避免 Metal 后端在矩阵乘法里保留 packed_float3。
    let texel_own = vec3<f32>(texel.own);
    let n = turn * ice_waves(texel_own, own_normal, far, c);
    let texel_dir = refract(normalize(i.near + turn * (texel_own - i.own)), i.normal, INTO_ICE) * turn;

    // 厚度：到最近的冰背面，或者冻在冰里、贴在冰后面的东西。后面那块冰没有记下背面，按一格算。
    let floor_at = ahead_of(textureLoad(behind_depth, vec2<i32>(i.clip.xy), 0));
    let leave_at = min(select(ahead + 1., first_exit, first_exit > ahead + 0.003 * ahead), floor_at);
    let straight = max(leave_at - ahead, 0.) * stretch;
    // 光进了冰走得更陡，斜着看时路程比直线短。
    let bent = refract(dir, n, INTO_ICE);
    let path = straight * c / max(-dot(bent, i.normal), 0.1);

    let soak = medium.rgb;
    let cloud = medium.a;
    let lost = soak + cloud;
    let mean_lost = dot(lost, vec3(0.3333));
    // 很厚的冰也还看得进去：颜色随厚度加深，越往后越慢。
    let deep_path = ICE_DEEP * (1. - exp(-path / ICE_DEEP));
    let clear_left = exp(-lost * deep_path);

    // 照进冰里的光：四周的天光和灯光，太阳直射，迎着光看时顺着视线散过来的那部分。
    let light = lit_clear(i, world, 1.);
    let around = light.around;
    let sun = light.sun;
    let facing = max(dot(i.normal, g.sun.xyz), 0.);
    let toward = dot(dir, g.sun.xyz);
    let spread = 1.44 - 1.2 * toward;
    let ahead_glow = 0.36 * 0.64 / (spread * sqrt(spread));
    let inside = around + sun * (0.3 + 0.7 * facing + ahead_glow);

    // 无限厚时回来多少，蓝光被吸得少，来回散射的次数多，所以深处发蓝。
    // Metal 的快速除法在 soak == 0 时可能算出略大于 1 的比值，先钳到非负避免开方出 NaN。
    let share = sqrt(max(1. - cloud / max(lost, vec3(1e-4)), vec3(0.)));
    let deep = (1. - share) / (1. + share);
    var glow = deep * (1. - exp(-(lost + soak) * deep_path)) * inside;

    let inner = inner_of(texel.own, texel_dir, path, mean_lost, texel.wide, far);
    glow = glow * mix(1., inner.left, 0.5) + inner.white * inside * mix(vec3(1.), exp(-soak), 0.6);

    // 贴图里不透明的地方是表面的霜，盖在上面。
    let rime = max(smoothstep(0.7, 0.98, shown.a) * 0.3, 0.13 * frost_at(texel, own_normal) * (1. - smoothstep(30., 70., far)));
    // 霜是冷白的；只取贴图的明暗，带上它的颜色会显得发褐。
    let skin = dot(albedo(shown.rgb), vec3(0.2126, 0.7152, 0.0722)) * vec3(0.90, 1.01, 1.10) * (around + sun * facing);

    // 反光：先在画面里找，找不到看天空；洞里没有天，按四周的光算。
    let v = -dir;
    let m = 1. - max(dot(n, v), 0.);
    // 冰块的棱角磨圆了，朝着四面八方反光，是一道亮边；薄到快没了的地方就是棱。
    let brink = exp(-floor(path / texel.wide) * texel.wide * 16.) * step(leave_at + 0.02 * ahead, floor_at) * (1. - smoothstep(10., 50., far));
    let shine = max((ICE_MIRROR + (1. - ICE_MIRROR) * m * m * m * m * m) * (1. - 0.6 * rime), 0.4 * brink);
    var r = reflect(dir, n);
    r = normalize(r + i.normal * max(0.02 - dot(r, i.normal), 0.));
    let open = smoothstep(0.1, 0.8, i.light.x);
    var mirrored_light = mix(around * 0.4, sky_mirror(r, 0.05), open * open);
    var echo = Echo(vec3(0.), 0., 0., vec3(0.));
    if shine > 0.03 && far < 160. {
        // 几乎贴着面看时，一个像素里挤着好几格的倒影，找到的只是碎片。
        echo = echo_in(i.near + i.normal * 0.02, r, 1., ICE_STEPS, 0.);
        mirrored_light = mix(mirrored_light, echo.color, echo.seen * smoothstep(0.03, 0.09, c));
    }
    mirrored_light = with_self(mirrored_light, i.near + i.normal * 0.02, r, echo);

    // 光从背后那一面出去时，斜得厉害就全反射回来，看到的是冰里映着的四周。
    // 每个面朝向不同，明暗也就不同，冰块的棱才看得出来。贴着别的方块的面没有这层反光，水不算。
    let outside = first_exit > ahead + 0.003 * ahead && (floor_at > leave_at + 0.02 * ahead || abs(floor_at - mark.y) < 0.01 * ahead);
    var turned = vec3(0.);
    var back = 0.;
    if outside {
        // 冰是整格的，背面总在整数的位置上。视线正好走过格子的分界时会有两个方向都凑巧是整数，
        // 所以连旁边几个像素一起看。
        var off = vec3(0.);
        for (var k = 0; k < 4; k++) {
            let step = select(y, x, k < 2) * select(-3., 3., (k & 1) == 0);
            let exit = marks_at(vec2<i32>(i.clip.xy) + select(vec2(0, 1), vec2(1, 0), k < 2) * select(-3, 3, (k & 1) == 0)).x;
            if exit > 50000. { continue; }
            let q = i.own + ((i.near + step.xyz) * (exit / (ahead + step.w)) - i.near) * turn;
            off += abs(q - round(q));
        }
        let ray = bent * turn;
        let side = select(select(vec3(0., 0., 1.), vec3(0., 1., 0.), off.y <= off.z), vec3(1., 0., 0.), off.x <= min(off.y, off.z));
        let square = 1. - dot(ray * side, ray * side);
        back = 0.65 * smoothstep(0.45, 0.75, square) * (1. - smoothstep(30., 90., far));
        // 从底下看上去，顶面映的是水里或地上，没有天；底面挨着水，中间没有空气，几乎不反光。
        let below = i.normal.y < -0.5;
        let wet = side.y > 0.5 && ray.y < 0. && floor_at < leave_at + 0.3 / (max(-dir.y, 0.05) * stretch) + 0.02 * ahead;
        back *= select(1., 0.3, below || wet);
        turned = mix(around * 0.4, sky_mirror(turn * (ray * (1. - 2. * side)), 0.15), select(open * open, 0., below));
    }

    // 折射：拿挪过位置的后面换掉原来的后面。画面里原来的已经在那里，只能乘和加。
    var left = clear_left * inner.left * (1. - rime) * (1. - shine);
    let echoed = left * back * turned;
    left *= 1. - back;
    let beyond = max(floor_at - leave_at, 0.) * stretch;
    let blur = min(cloud * path, 1.5) * 0.025 * min(path + beyond, 6.) / max(ahead, 0.5);
    let moved = through_ice(i, i.near + bent * path, min(beyond, 400.), dir, blur, smoothstep(0.05, 0.4, c));
    let old = textureLoad(behind_color, vec2<i32>(i.clip.xy), 0).rgb;
    var add = echoed + left * max(moved - old, vec3(0.));
    left *= min(moved / max(old, vec3(1e-4)), vec3(1.));

    add += (glow * (1. - rime) + skin * rime) * (1. - shine) + mirrored_light * shine;
    add += min(sun * 3.14159 * ice_glint(n, v, g.sun.xyz), vec3(40.)) * (1. - 0.8 * rime);
    return Slab(add, left);
}
