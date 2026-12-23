// 玻璃透亮的部分：不散光的整方块，只留反光和按厚度染上的颜色。
// 边框是实心的，和墙一样先画进几何贴图（glass_frame.wgsl），这里跳过；背面不画，厚度算在正面上。
const INTO_GLASS = 0.6667; // 1 / 1.5
const GLASS_MIRROR = 0.04;
const GLASS_DEEP = 2.5;    // 一长排玻璃也只染这么深，不会黑成一片
const GLASS_LEAST = 1.;   // 靠近棱的地方很薄，也按这么厚上色，一整块颜色才均匀
const GLASS_STEPS = 48;
const GLINT_LEAST = 0.001; // 太阳高光比这还暗就看不见，不去查阴影
const GLASS_VEIL = 0.45;  // 贴着面看过去也只盖住这么多，不然薄薄一片会变成实心白板

// 照到透明体上的光。
struct Lit {
    around: vec3<f32>, // 四周的天光和灯光
    sun: vec3<f32>,    // 太阳或月亮直射，还没乘朝向
}

// `needed`：直射光最后会乘上多大的倍数。乘完也看不见时，不查阴影，直接当没有。
fn lit_clear(i: Thick, world: vec3<f32>, needed: f32) -> Lit {
    let lit = vec4(i.light.xy, 0., 0.);
    let around = 0.5 * (surrounding(i.normal, lit, i.light.z) + surrounding(vec3(0., 1., 0.), lit, i.light.z));
    var sun = day.main_light.rgb * smoothstep(0.35, 0.95, i.light.x);
    if max(sun.r, max(sun.g, sun.b)) * needed < GLINT_LEAST {
        sun = vec3(0.);
    } else {
        sun *= sunlit(shadow_place(world, i.normal), world) * ground_shade(world);
    }
    return Lit(around, sun);
}

// 不做折射：平的玻璃看出去几乎不变形，按画面去挪，后面的细框会撕开或变成两条。
// `nearest`：最靠近眼睛的那块，只有它在画面里找倒影，后面的只映天。
fn glass_body(i: Thick, soak: vec3<f32>, first_exit: f32, nearest: bool) -> Slab {
    let far = length(i.near);
    let dir = i.near / far;
    let n = i.normal;
    let ahead = ahead_of(i.clip.z);
    let stretch = far / ahead;
    let c = max(-dot(dir, n), 0.03);
    let glare = 3.14159 * ice_glint(n, -dir, g.sun.xyz);
    let light = lit_clear(i, i.near + g.eye_time.xyz, glare);

    let floor_at = ahead_of(textureLoad(behind_depth, vec2<i32>(i.clip.xy), 0));
    let leave_at = min(select(ahead + 1., first_exit, first_exit > ahead + 0.003 * ahead), floor_at);
    let straight = max(leave_at - ahead, 0.) * stretch;
    let bent = refract(dir, n, INTO_GLASS);
    let path = straight * c / max(-dot(bent, n), 0.1);
    let tinted = exp(-soak * GLASS_DEEP * (1. - exp(-max(path, GLASS_LEAST) / GLASS_DEEP)));

    let m = 1. - c;
    let shine = min(GLASS_MIRROR + (1. - GLASS_MIRROR) * m * m * m * m * m, GLASS_VEIL);
    let r = reflect(dir, n);
    let open = smoothstep(0.1, 0.8, i.light.x);
    var echo = Echo(vec3(0.), 0., 0., vec3(0.));
    var mirrored = mix(light.around * 0.4, sky_mirror(r, 0.02), open * open);
    if nearest && far < 160. && shine > 0.06 {
        echo = echo_in(i.near + n * 0.02, r, 1., GLASS_STEPS, 0.);
        mirrored = mix(mirrored, echo.color, echo.seen * smoothstep(0.12, 0.3, c));
    }
    // 正对着玻璃时反光最弱，也正是照得见自己的时候，不按反光强弱省掉。
    if nearest { mirrored = with_self(mirrored, i.near + n * 0.02, r, echo); }

    let left = tinted * (1. - shine);
    var add = mirrored * shine;
    // 高光是一格格的反光，跟着天色走，叠在后面的东西上，不挡住它。远得一个像素盖住几格时淡掉。
    let px = max(length(dpdx(i.uv)), length(dpdy(i.uv))) * 16.;
    let glint = glass_texel(i.uv, i.tile) * (1. - smoothstep(0.8, 2.5, px));
    // 染色玻璃贴图上淡淡的底色是给低档用的，这里的颜色按厚度算。
    add += albedo(glint.rgb) * light.around * 0.35 * smoothstep(0.5, 0.9, glint.a);
    add += min(light.sun * glare, vec3(20.));
    return Slab(add, left);
}
