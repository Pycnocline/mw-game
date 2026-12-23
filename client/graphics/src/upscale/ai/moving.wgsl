// 走动时在绘制网格上回查原始样本。近两帧取四点，后十帧只取最近点。
struct MotionSum {
    color: vec4f,   // 加权颜色、总权重
    moment: vec4f,  // 加权偏移、权重平方和、绿色二阶矩
}

fn motion_add(s: ptr<function, MotionSum>, rgb: vec3f, w: f32, offset: vec2f) {
    (*s).color += vec4f(rgb * w, w);
    (*s).moment += vec4f(offset * w, w * w, w * rgb.g * rgb.g);
}

fn motion_color(s: vec4f) -> vec3f {
    return pow(clamp(s.rgb / s.w, vec3f(0.0), vec3f(1.0)), vec3f(1.0 / (0.82 * 2.2)));
}

fn motion_stats(s: MotionSum) -> vec4f {
    let w = s.color.w;
    let variance = max(0.0, s.moment.w / w - sq(s.color.g / w));
    return vec4f(s.moment.xy / w * 3.0, sqrt(s.moment.z) / w, sqrt(variance) * 5.0);
}

fn motion_agree(visible: f32, guard: f32, sky: bool, depth: f32, rel: f32) -> f32 {
    let strict = select(1.0 / (1.0 + sq(rel / 0.105)),
        select(0.0, 1.0, depth > 1.5 * globals.planes.y), sky);
    return (0.2 + 0.8 * visible) * (1.0 - guard) + strict * guard;
}

fn moving(pos: vec2u) -> Input {
    let size = vec2f(globals.size.xy);
    let near = globals.planes.x;
    let far = globals.planes.y;
    var anchor = (vec2f(pos) + 0.5) * size / vec2f(globals.size.zw);
    var live = 1.0;
    var short_live = 1.0;
    var depth = 0.0;
    var first_speed = 0.0;
    var sky = false;
    var translated = false;
    var edge = 0.0;
    var low = vec3f(1.0);
    var high = vec3f(0.0);
    var present: vec4f;
    var wide: vec4f;
    var narrow: MotionSum;
    var box: MotionSum;
    var first: vec4f;

    for (var i = 0u; i < min(12u, globals.state.x); i++) {
        if any(anchor < vec2f(0.0)) || any(anchor >= size) || live < 0.002 { break; }
        let pose = globals.poses[i];
        let shifted = pose.jitter.z > 0.5;
        let at = anchor + pose.jitter.xy;
        let center = clamp(vec2i(at), vec2i(0), vec2i(globals.size.xy) - 1);
        let delta = vec2f(center) + 0.5 - at;
        let base = vec2i(floor(at - 0.5));
        var taps: array<Pixel, 4>;
        var g: Pixel;
        if i < 2u {
            // 最近点也在四点内；边界外的读取钳到边界，核的偏移仍按原坐标计算。
            for (var k = 0; k < 4; k++) {
                taps[k] = fetch(i, base + vec2i(k % 2, k / 2));
            }
            let slot = clamp(center - base, vec2i(0), vec2i(1));
            g = taps[slot.x + 2 * slot.y];
        } else {
            g = fetch(i, center);
        }
        let speed = length(g.motion);
        let nearest = abs(g.depth - depth) / max(0.025, depth);
        var step_motion = g.motion;
        var best = 0.0;
        if i >= 2u {
            if (nearest > 0.4 && (edge > 0.3 || sky)) || (g.depth < 0.55 * depth && shifted) {
                break;
            }
            best = 1.0 / (1.0 + sq(nearest * 2.5));
            let gate = live * (1.0 - 0.82 * g.reaction);
            let guard = select(edge, 1.0, sky);
            let mass = gate * motion_agree(best, guard, sky, g.depth, nearest);
            let d2 = dot(delta, delta);
            let broad = exp(-5.555556 * d2);
            let bounded = clamp(g.rgb, low - 0.035, high + 0.035);
            wide += vec4f(bounded, 1.0) * (short_live * best * broad);
            motion_add(&narrow, bounded, mass * exp(-10.521 * d2), delta);
            let tent = clamp((0.34 - abs(delta)) * 5.555556, vec2f(0.0), vec2f(1.0));
            motion_add(&box, bounded, mass * (tent.x * tent.y + 0.035 * broad), delta);
        } else {
            if i == 0u {
                first_speed = speed;
                sky = g.depth >= 1.5 * far;
                first = vec4f(delta * 2.0, speed / (speed + 0.45), g.reaction);
            }
            // 平移时天空可能没有运动矢量；旧帧整个足迹都在前方时停止回查。
            var farthest = 0.0;
            if shifted || translated {
                for (var k = 0; k < 4; k++) {
                    let q = taps[k];
                    farthest = max(farthest, q.depth);
                    let diff = g.motion - q.motion;
                    let gap = abs(g.depth - q.depth) / max(g.depth, q.depth);
                    let dv = clamp((dot(diff, diff) - 0.035) * 3.0, 0.0, 1.0);
                    edge = max(edge, dv * min(1.0, gap * 6.0));
                }
            }
            if translated && farthest + 0.04 * depth + 0.02 < depth { break; }
            if i > 0u && shifted && nearest > 0.4 && (edge > 0.3 || sky) { break; }
            let guard = select(0.0, select(edge, 1.0, sky), i > 0u && shifted);
            var flow = 0.0;
            var weighted_motion = vec2f(0.0);
            for (var k = 0; k < 4; k++) {
                let p = taps[k];
                let offset = vec2f(base + vec2i(k % 2, k / 2)) + 0.5 - at;
                let d2 = dot(offset, offset);
                let diff = g.motion - p.motion;
                if dot(diff, diff) < 0.08 {
                    let f = (1.0 - abs(offset.x)) * (1.0 - abs(offset.y));
                    flow += f;
                    weighted_motion += p.motion * f;
                }
                if i == 0u {
                    low = min(low, p.rgb);
                    high = max(high, p.rgb);
                    present += vec4f(p.rgb, 1.0) * kernel(d2, 0.365);
                }
                let rel = abs(p.depth - depth) / max(0.025, depth);
                let visible = select(1.0, 1.0 / (1.0 + sq(rel * 2.5)), i > 0u);
                best = max(best, visible);
                let gate = live * select(1.0, 1.0 - 0.82 * p.reaction, i > 0u);
                let agree = motion_agree(select(visible, 1.0, first_speed < 0.002),
                    guard, sky, p.depth, rel);
                let clipped = clamp(p.rgb, low - 0.05, high + 0.05);
                let broad = kernel(d2, select(0.36, 0.30, i > 0u));
                wide += vec4f(clipped, 1.0) * (short_live * visible * broad);
                let tolerance = 0.016 + 0.25 * (high - low);
                let bounded = clamp(p.rgb, low - tolerance, high + tolerance);
                let safe = p.rgb + (bounded - p.rgb) * guard;
                motion_add(&narrow, safe, gate * agree * kernel(d2, 0.218), offset);
                let tent = clamp((0.34 - abs(offset)) / 0.18, vec2f(0.0), vec2f(1.0));
                let weight = tent.x * tent.y + 0.035 * kernel(d2, 0.36);
                motion_add(&box, safe, gate * weight * agree, offset);
            }
            if flow > 0.0 { step_motion = weighted_motion / flow; }
        }

        // 当前帧深度按最近点投到前一帧，运动沿未加抖动的坐标累积。
        let z = select((far - near * far / g.depth) / (far - near), 1.0, g.depth >= 1.5 * far);
        let uv = 2.0 * (vec2f(center) + 0.5) / size;
        let scale = pose.row.x * (uv.x - 1.0) + pose.row.y * (1.0 - uv.y)
            + pose.row.z * (z - 1.0) + pose.row.w;
        if scale <= 0.0 { break; }
        depth = select(g.depth * scale, 2.0 * far, z >= 1.0);
        let reaction = max(0.0, 1.0 - g.reaction);
        short_live *= 0.80 * reaction * min(1.0, 4.0 * best);
        let decay = select(0.927, 0.999, speed < 0.002) * reaction;
        if i >= 2u {
            live *= decay * min(1.0, 12.0 * best);
        } else {
            live *= decay;
            if i > 0u && speed >= 0.002 { live *= min(1.0, 12.0 * best); }
        }
        live *= 1.0 - 0.42 * edge;
        short_live *= 1.0 - 0.40 * edge;
        anchor += step_motion;
        translated = shifted;
    }

    // 四组三色连续占十二个通道，后跟首帧信息和两组长时统计量。
    let a = motion_color(present);
    let b = motion_color(wide);
    let c = motion_color(narrow.color);
    let d = motion_color(box.color);
    return Input(vec4f(a, b.x), vec4f(b.yz, c.xy), vec4f(c.z, d),
        first, motion_stats(narrow), motion_stats(box));
}
