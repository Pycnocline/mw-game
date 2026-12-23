// 镜头在云里或云上时，挡在景物前面的那一段云。由 air.wgsl 盖雾时一起盖上。
// 云在 `p` 处能占几成：载具里面和照不到天的屋里没有云，到边上平滑过渡。
fn cloud_room(p: vec3<f32>) -> f32 {
    var room = smoothstep(0.1, 0.6, air_open(p, 1.));
    if g.cabin_half.w > 0. {
        let out = abs((g.cabin * vec4(p, 1.)).xyz) - g.cabin_half.xyz;
        room *= smoothstep(-2., 0., max(out.x, max(out.y, out.z)));
    }
    return room;
}

const CLOUD_BEFORE_STEPS = 8;

// 从 `near` 到 `far` 这一段视线上的云挡住几成。近处走得密。
fn cloud_before(dir: vec3<f32>, near: f32, far: f32, jitter: f32) -> f32 {
    var sum = 0.;
    for (var k = 0; k < CLOUD_BEFORE_STEPS; k++) {
        let part = (f32(k) + jitter) / f32(CLOUD_BEFORE_STEPS);
        let p = g.eye_time.xyz + dir * (near + (far - near) * part * part);
        let stride = (far - near) * 2. * part / f32(CLOUD_BEFORE_STEPS);
        let d = mass_density(p, mass_cover(p.xz), stride);
        if d > 0. { sum += d * stride * cloud_room(p); }
    }
    return 1. - exp(-sum * CLOUD_THICK);
}

// 镜头在云里或云上时，挡在 `to` 那个东西前面的云。云图只有整条视线上的云，所以颜色取云图的，
// 挡住多少另量到这个东西为止；远得快穿出云层时直接用云图，和旁边的天空接得上。
// `gone` 是这个东西融进天空的程度，融得越多越要和旁边天空上的云一样。
fn cloud_between(to: vec3<f32>, gone: f32, jitter: f32) -> vec4<f32> {
    let eye = g.eye_time.xyz;
    let over = aloft(eye.y);
    if over <= 0. || !on(FX_CLOUDS) { return vec4(0.); }
    let d = length(to);
    let dir = to / d;
    let span = cloud_span(eye, dir);
    if span.y <= span.x || d <= span.x { return vec4(0.); }
    let sheet = cloud_seen(eye, dir);
    if sheet.a <= 0.002 { return vec4(0.); }
    let whole = max(smoothstep(0.5, 1., (d - span.x) / (span.y - span.x)) * smoothstep(100., 200., d), gone);
    if whole >= 1. { return sheet * over; }
    let part = min(cloud_before(dir, span.x, min(d, span.y), jitter) / sheet.a, 1.);
    return sheet * over * mix(part, 1., whole);
}
