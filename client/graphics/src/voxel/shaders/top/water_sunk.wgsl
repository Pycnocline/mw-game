// 镜头在水里：到眼前的光一路被水吸走，水里又散进来天光和日光，水底有光斑，水中有光柱。
const SUNK_STEPS = 14;

fn sunk_tone() -> vec3<f32> { return WATER_TONE[u32(planar.sunk.w)]; }
fn is_sunk() -> bool { return planar.sunk.x > -1e5; }

@fragment fn sunk_fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(at.xy);
    let size = vec2<f32>(textureDimensions(water_depth));
    let depth = textureLoad(water_depth, p, 0);
    let to = from_eye(at.xy / size, depth);
    let far = length(to);
    let dir = to / far;
    let surface = planar.sunk.x;
    let light = planar.sunk.yz;
    let tone = sunk_tone();
    let sea = sea_at(g.eye_time.xyz);
    let extinct = extinct_in(sea, tone);
    // 没有画出水面的地方（加载范围之外）也只算到水面为止。
    var path = min(far, 160.);
    if dir.y > 1e-3 { path = min(path, (surface - g.eye_time.y) / dir.y); }

    var seen = textureLoad(behind_color, p, 0).rgb;
    let world = g.eye_time.xyz + to;
    let deep = surface - world.y;
    // 水自己的面（隔着玻璃的侧面）后面是空气，那里的光没有穿过这么深的水。
    let pane = textureLoad(behind_depth, p, 0) != depth;
    if depth < 1. && deep > 0.05 && !pane {
        let width = far * length(lens.down.xyz) / size.y;
        seen *= exp(-extinct * 0.8 * deep) * caustic_on(world, deep, light, width);
    }

    // 沿视线散进来的光。日光照得到的地方才有，光斑拉长了就是光柱。
    let way = sun_in_water();
    let c = dot(dir, way);
    // 水把光大多往前散，对着日月看最亮。
    let sun = day.main_light.rgb * smoothstep(0.2, 0.8, light.x) * (0.35 + 0.5 * min(lobe(c, 0.75), 12.));
    let around = surrounding(vec3(0., 1., 0.), vec4(light, 0., 0.), 1.);
    let start = grain(at.xy);
    // 走到这么远就看不见更远处散来的光了。
    let reach = min(path, 24.);
    var glow = vec3(0.);
    for (var k = 0; k < SUNK_STEPS; k++) {
        let a = (f32(k) + start) / f32(SUNK_STEPS);
        let s = reach * a * a;
        let q = g.eye_time.xyz + dir * s;
        let under = max(surface - q.y, 0.);
        let ray = net_at(q.xz + way.xz / way.y * under + vec2(0.16, 0.10) * g.eye_time.w, NET_WIDE.y, 0.45);
        let beam = air_sunlit(q) * mix(1., ray * ray, 0.75);
        let step_long = reach * 2. * a / f32(SUNK_STEPS);
        glow += exp(-extinct * s) * step_long * (sun * beam * exp(-extinct * under / way.y) + around * exp(-extinct * under));
    }
    // 更远处的水按最后一点的亮度补齐。
    let rest = exp(-extinct * reach) - exp(-extinct * path);
    let low = max(surface - (g.eye_time.y + dir.y * reach), 0.);
    glow += rest / extinct * (around + sun * 0.8) * exp(-extinct * low);
    return vec4(seen * exp(-extinct * path) + scatter_in(sea, tone) * glow, 1.);
}
