// 天空全景：横向一圈，纵向从地平线到天顶（地平线附近更密）。日月方向变了才重画。
// 前面拼接 daylight.wgsl。公式与 mw-scene 的 atmosphere.rs 逐项相同。
@group(0) @binding(0) var<uniform> day: Daylight;
@group(0) @binding(1) var clear_table: texture_2d<f32>;
@group(0) @binding(2) var spread_table: texture_2d<f32>;

const PI = 3.14159265;
const GROUND = 6360.;
const TOP = 6460.;
const HEIGHT = 0.2;
const STEPS = 32;
const RAYLEIGH = vec3(5.802e-3, 13.558e-3, 33.1e-3);
const MIE = vec3(20e-3, 25e-3, 32e-3);
const MIE_EXTINCTION = vec3(21.5e-3, 26.8e-3, 34e-3);
const OZONE = vec3(0.650e-3, 1.881e-3, 0.085e-3);
const FORWARD = 0.76;

struct Out { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32> }

@vertex fn vs(@builtin(vertex_index) k: u32) -> Out {
    let p = vec2(f32((k << 1u) & 2u), f32(k & 2u));
    return Out(vec4(p.x * 2. - 1., 1. - p.y * 2., 0., 1.), p);
}

fn look_up(table: texture_2d<f32>, uv: vec2<f32>) -> vec3<f32> {
    let last = vec2<i32>(textureDimensions(table)) - 1;
    let at = clamp(uv, vec2(0.), vec2(1.)) * vec2<f32>(last);
    let i = min(vec2<i32>(at), last - 1);
    let f = at - vec2<f32>(i);
    let low = mix(textureLoad(table, i, 0), textureLoad(table, i + vec2(1, 0), 0), f.x);
    let high = mix(textureLoad(table, i + vec2(0, 1), 0), textureLoad(table, i + vec2(1, 1), 0), f.x);
    return mix(low, high, f.y).rgb;
}

fn through(r: f32, mu: f32) -> vec3<f32> {
    let horizon = -sqrt(max(1. - (GROUND / r) * (GROUND / r), 0.));
    let shown = clamp((mu - horizon) / 0.018 + 0.5, 0., 1.);
    let u = sqrt(clamp((mu - horizon) / (1. - horizon), 0., 1.));
    return look_up(clear_table, vec2(u, sqrt(max((r - GROUND) / (TOP - GROUND), 0.)))) * shown;
}

@fragment fn fs(i: Out) -> @location(0) vec4<f32> {
    let around = (i.uv.x - 0.5) * 2. * PI;
    let up = i.uv.y * i.uv.y * PI * 0.5;
    let dir = vec3(cos(around) * cos(up), sin(up), sin(around) * cos(up));
    let at = vec3(0., GROUND + HEIGHT, 0.);
    let inside = at.y * at.y * (dir.y * dir.y - 1.) + TOP * TOP;
    let step = (sqrt(inside) - at.y * dir.y) / f32(STEPS);
    let c = vec2(dot(dir, day.sun.xyz), dot(dir, day.moon.xyz));
    let rayleigh = 3. / (16. * PI) * (1. + c * c);
    let g2 = FORWARD * FORWARD;
    let mie = 3. / (8. * PI) * (1. - g2) / (2. + g2) * (1. + c * c)
        / pow(1. + g2 - 2. * FORWARD * c, vec2(1.5));
    var sum = vec3(0.);
    var left = vec3(1.);
    for (var k = 0; k < STEPS; k++) {
        let p = at + dir * ((f32(k) + 0.5) * step);
        let r = length(p);
        let h = r - GROUND;
        let thin = RAYLEIGH * exp(-h / 8.);
        let dust = exp(-h / 1.2);
        let loss = thin + MIE_EXTINCTION * dust + OZONE * max(1. - abs(h - 25.) / 15., 0.);
        let fade = exp(-loss * step);
        let gain = left * (1. - fade) / max(loss, vec3(1e-7));
        let mu = vec2(dot(day.sun.xyz, p), dot(day.moon.xyz, p)) / r;
        let v = sqrt(max(h / (TOP - GROUND), 0.));
        let all = thin + MIE * dust;
        sum += gain * day.sun_light.rgb * ((thin * rayleigh.x + MIE * dust * mie.x) * through(r, mu.x)
            + all * look_up(spread_table, vec2(mu.x * 0.5 + 0.5, v)));
        sum += gain * day.moon_light.rgb * ((thin * rayleigh.y + MIE * dust * mie.y) * through(r, mu.y)
            + all * look_up(spread_table, vec2(mu.y * 0.5 + 0.5, v)));
        left *= fade;
    }
    return vec4(sum * PI + day.night.rgb, 1.);
}
