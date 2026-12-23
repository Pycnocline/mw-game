// 静止时同屏递推。每个像素只由一个线程更新，没有邻居读写竞争。
struct StillState {
    narrow: vec4f,
    moment: vec4f,
    box_sum: vec4f,
}

fn restore(s: Stored) -> StillState {
    let rb = unpack2x16float(s.others.x);
    let c = vec4f(rb.x, s.narrow_moment.x, rb.y, s.narrow_moment.y);
    return StillState(c, vec4f(unpack2x16float(s.others.y), s.narrow_moment.zw),
                      unpack4(s.others.zw));
}

fn compact(s: StillState) -> Stored {
    return Stored(vec4f(s.narrow.yw, s.moment.zw), vec4u(pack2x16float(s.narrow.xz),
                  pack2x16float(s.moment.xy), packed4(s.box_sum)));
}

fn spread(color: vec4f, green2: f32) -> f32 {
    if color.w <= 0.0 { return 0.0; }
    return max(0.0, green2 / color.w - sq(color.y / color.w));
}

fn adjust(color: vec4f, scale: f32) -> vec4f {
    if color.w <= 0.0 || scale == 1.0 { return vec4f(1.0); }
    let t = clamp(color.xyz / color.w, vec3f(0.0), vec3f(1.0));
    let denom = vec3f(1.0) + (scale - 1.0) * pow(t, vec3f(1.0 / 0.82));
    let factor = pow(vec3f(scale) / denom, vec3f(0.82));
    return vec4f(factor, factor.y / denom.y);
}

fn decay(prev: StillState, retain: f32, exposure: f32) -> StillState {
    let c = prev.narrow;
    let d = prev.box_sum;
    let cg = min(retain, 8.0 / max(0.01, c.w));
    let dg = min(retain, 8.0 / max(0.01, d.w));
    let scale = adjust(c, exposure);
    let cn = c * vec4f(scale.xyz, 1.0) * cg;
    let dn = d * vec4f(adjust(d, exposure).xyz, 1.0) * dg;
    var green2 = 0.0;
    if cn.w > 0.0 {
        let v = spread(c, prev.moment.w) * sq(scale.w);
        green2 = cn.w * (v + sq(cn.y / cn.w));
    }
    return StillState(cn, vec4f(prev.moment.xy * cg, prev.moment.z * sq(cg), green2), dn);
}

fn still_step(id: vec2u, frame: u32, history: ptr<function, StillState>, exposure: f32) -> Input {
    let low = globals.size.xy;
    let pos = (vec2f(id) + 0.5) * vec2f(low) / vec2f(globals.size.zw) + globals.poses[frame].jitter.xy;
    let nearest = clamp(vec2i(pos), vec2i(0), vec2i(low) - 1);
    let guide = fetch(frame, nearest);
    let speed = length(guide.motion);
    let live = select((1.0 - guide.reaction) * exp(-speed * 12.0), 0.0, speed > 0.2);
    var state = decay(*history, 0.999 * live, exposure);
    var keep = state;
    var current = vec4f(0.0);
    let base = vec2i(floor(pos - 0.5));
    for (var k = 0; k < 4; k++) {
        let coord = base + vec2i(k % 2, k / 2);
        let pixel = fetch(frame, coord);
        let color = vec4f(pixel.rgb, 1.0);
        let delta = vec2f(coord) + 0.5 - pos;
        let d2 = dot(delta, delta);
        current += color * kernel(d2, 0.365);
        let w = kernel(d2, 0.218);
        let moment = vec4f(delta * w, sq(w), w * sq(pixel.rgb.y));
        let ramp = (vec2f(0.34) - abs(delta)) / 0.18;
        let edge = clamp(ramp, vec2f(0.0), vec2f(1.0));
        let contribution = color * (edge.x * edge.y + 0.035 * kernel(d2, 0.36));
        state.narrow += color * w;
        state.moment += moment;
        state.box_sum += contribution;
        // 本帧显示雨滴，下一帧不要保留它。
        if pixel.reaction < 0.8 {
            keep.narrow += color * w;
            keep.moment += moment;
            keep.box_sum += contribution;
        }
    }
    if live == 0.0 { keep = StillState(); }
    *history = keep;
    let a = motion_color(current);
    let b = pow(guide.rgb, vec3f(1.0 / (2.2 * 0.82)));
    let c = motion_color(state.narrow);
    let d = motion_color(state.box_sum);
    let offset = 2.0 * (vec2f(nearest) + 0.5 - pos);
    let m0 = vec4f(offset, speed / (speed + 0.45), guide.reaction);
    let stats = motion_stats(MotionSum(state.narrow, state.moment));
    return Input(vec4f(a, b.x), vec4f(b.yz, c.xy), vec4f(c.z, d), m0, stats, stats);
}

fn still(id: vec2u) -> Input {
    let i = id.y * globals.size.z + id.x;
    var state: StillState;
    var scale = 1.0;
    if globals.planes.w > 0.5 {
        // 行走结束后，只用刚停下时的上帧重建历史。fetch 已换到本帧曝光。
        _ = still_step(id, 1u, &state, 1.0);
    } else if globals.state.y > 0u {
        state = restore(fixed_state[i]);
        scale = ratio();
    }
    let samples = still_step(id, 0u, &state, scale);
    fixed_state[i] = compact(state);
    return samples;
}
