// 只从当前和过去的低分网格取样。所有距离均用低分绘制像素表示。
#include <algorithm>
#include <cmath>
#include <exception>
#include <vector>
using std::clamp;
using std::max;
using std::min;

struct Pixel {
    float c[3], depth, mx, my, reaction;
};
struct Pose {
    float jx, jy, zx, zy, zz, zw, near, far, exposure, moving;
};
// 与 Python 端连续排列的单精度数组共用内存。
static_assert(sizeof(float) == 4 && sizeof(Pixel) == 7 * 4 && sizeof(Pose) == 10 * 4);

struct Sum {
    float rgb[3]{}, total{}, dx{}, dy{}, squares{}, var{};
    void add(const float *c, float w, float x, float y) {
        for (int k = 0; k < 3; k++)
            rgb[k] += w * c[k];
        total += w;
        dx += w * x;
        dy += w * y;
        squares += w * w;
        var += w * c[1] * c[1];
    }
};
inline float sq(float x) { return x * x; }
inline float kernel(float d2, float sigma) { return std::exp(-0.5f * d2 / sq(sigma)); }

// 每帧每个输入像素只做一次曝光变换，随后按几何位置聚合原始样本。
template<bool sparse>
static int collect(int w, int h, int n, const Pixel **frames, const Pose *pose, float *out) try {
    std::vector<Pixel> stack(n * w * h);
    for (int i = 0; i < n; i++) {
        const auto &v = pose[i];
        float ratio = pose[0].exposure / v.exposure;
        for (int p = 0; p < w * h; p++) {
            auto &pix = stack[i * w * h + p];
            pix = frames[i][p];
            for (float &c : pix.c) {
                float base = std::pow(c, 2.2f);
                c = std::pow(base * ratio / (1 + base * (ratio - 1)), .82f);
            }
            pix.mx *= w;
            pix.my *= h;
        }
    }
    for (int y = 0; y < h * 2; y++)
        for (int x = 0; x < w * 2; x++, out += 24) {
            Sum total[4];
            float ax = (x + .5f) * .5f, ay = (y + .5f) * .5f;
            float live = 1, depth = 0, first = 0, move = 0, shortLive = 1;
            float constraint = 0;
            bool sky = false;
            float low[3] = {1, 1, 1}, high[3] = {0, 0, 0};
            for (int i = 0; i < n; i++) {
                if (ax < 0 || ay < 0 || ax >= w || ay >= h || live < .002f)
                    break;
                const auto &v = pose[i];
                const Pixel *grid = stack.data() + w * h * i;
                float rx = ax + v.jx, ry = ay + v.jy;
                int px = clamp((int)rx, 0, w - 1), py = clamp((int)ry, 0, h - 1);
                int bx = (int)std::floor(rx - .5f), by = (int)std::floor(ry - .5f);
                auto &g = grid[py * w + px];
                float speed = std::sqrt(sq(g.mx) + sq(g.my));
                if (sparse && i >= 2) {
                    // 旧帧只找最接近的子像素，不重复读取其余三个远处样本。
                    float rel = std::abs(g.depth - depth) / max(.025f, depth);
                    if ((rel > .4f && (constraint > .3f || sky)) ||
                        (g.depth < .55f * depth && v.moving > .5f))
                        break;
                    float visible = 1.f / (1.f + sq(rel * 2.5f));
                    float reaction = max(0.f, 1 - g.reaction);
                    float gate = live * (1 - .82f * g.reaction);
                    float sx = px + .5f - rx, sy = py + .5f - ry;
                    float d2 = sx * sx + sy * sy;
                    float guard = max(constraint, sky ? 1.f : 0.f);
                    float strict = sky ? float(g.depth > 1.5f * v.far) : 1.f / (1.f + sq(rel / .105f));
                    float agree = (.2f + .8f * visible) * (1 - guard) + strict * guard;
                    float broad = std::exp(-5.555556f * d2);
                    float weight = shortLive * visible * broad;
                    total[1].total += weight;
                    float safe[3];
                    for (int k = 0; k < 3; k++) {
                        float bounded = clamp(g.c[k], low[k] - .035f, high[k] + .035f);
                        total[1].rgb[k] += bounded * weight;
                        safe[k] = bounded;
                    }
                    float mass = gate * agree;
                    float sharp = std::exp(-10.521f * d2);
                    total[2].add(safe, mass * sharp, sx, sy);
                    float box = clamp((.34f - std::abs(sx)) * 5.555556f, 0.f, 1.f) *
                                clamp((.34f - std::abs(sy)) * 5.555556f, 0.f, 1.f);
                    total[3].add(safe, mass * (box + .035f * broad), sx, sy);
                    float z = g.depth >= 1.5f * v.far
                                ? 1.f
                                : (v.far - v.near * v.far / g.depth) / (v.far - v.near);
                    float scale = v.zx * (2 * (px + .5f) / w - 1) + v.zy * (1 - 2 * (py + .5f) / h) +
                                  v.zz * (z - 1) + v.zw;
                    if (scale <= 0.f)
                        break;
                    depth = z >= 1 ? 2 * v.far : g.depth * scale;
                    shortLive *= .80f * reaction * min(1.f, 4 * visible);
                    live *= (speed < .002f ? .999f : .927f) * reaction * min(1.f, 12 * visible);
                    live *= 1 - .42f * constraint;
                    shortLive *= 1 - .40f * constraint;
                    ax += g.mx;
                    ay += g.my;
                    continue;
                }
                if (!i) {
                    move = speed;
                    sky = g.depth >= 1.5f * v.far;
                    first = g.reaction;
                    out[12] = (px + .5f - rx) * 2;
                    out[13] = (py + .5f - ry) * 2;
                    out[14] = speed / (speed + .45f);
                    out[15] = first;
                }
                float best = 0, fx = 0, fy = 0, flow = 0;
                // 单独判断视差突变。平移时的天空运动可能为零，不能把零运动当成无遮挡。
                float edge = 0;
                bool translated = (i > 0 && pose[i - 1].moving > .5f);
                float farthest = 0;
                if (v.moving > .5f || translated)
                    for (int dy = 0; dy < 2; dy++)
                        for (int dx = 0; dx < 2; dx++) {
                            auto &q = grid[clamp(by + dy, 0, h - 1) * w + clamp(bx + dx, 0, w - 1)];
                            farthest = max(farthest, q.depth);
                            float dv = sq(g.mx - q.mx) + sq(g.my - q.my);
                            float gap = std::abs(g.depth - q.depth) / max(g.depth, q.depth);
                            edge = max(edge, clamp((dv - .035f) * 3.f, 0.f, 1.f) * min(1.f, gap * 6));
                        }
                // 当整个旧采样足迹都是更近的遮挡面，禁止跨过遮挡继续搜索。
                if (translated && farthest + .04f * depth + .02f < depth)
                    break;
                constraint = max(constraint, edge);
                float nearest = std::abs(g.depth - depth) / max(.025f, depth);
                if (i && v.moving > .5f && nearest > .4f && (constraint > .3f || sky))
                    break;
                for (int dy = 0; dy < 2; dy++)
                    for (int dx = 0; dx < 2; dx++) {
                        int u = clamp(bx + dx, 0, w - 1), l = clamp(by + dy, 0, h - 1);
                        auto &p = grid[l * w + u];
                        float sx = bx + dx + .5f - rx, sy = by + dy + .5f - ry;
                        float d2 = sx * sx + sy * sy;
                        if (sq(g.mx - p.mx) + sq(g.my - p.my) < .08f) {
                            float f = (1 - std::abs(sx)) * (1 - std::abs(sy));
                            flow += f;
                            fx += p.mx * f;
                            fy += p.my * f;
                        }
                        if (!i) {
                            for (int k = 0; k < 3; k++) {
                                low[k] = min(low[k], p.c[k]);
                                high[k] = max(high[k], p.c[k]);
                            }
                            total[0].add(p.c, kernel(d2, .365f), sx, sy);
                        }
                        float rel = std::abs(p.depth - depth) / max(.025f, depth);
                        float visible = i ? 1.f / (1.f + sq(rel * 2.5f)) : 1.f;
                        best = max(best, visible);
                        float gate = live * (i ? 1 - .82f * p.reaction : 1.f);
                        float clipped[3];
                        for (int k = 0; k < 3; k++)
                            clipped[k] = clamp(p.c[k], low[k] - .05f, high[k] + .05f);
                        // 短时、宽核与长时、窄核并存，供网络按位置选择。
                        float agree = move < .002f ? 1.f : visible;
                        float guard = (i && v.moving > .5f) ? max(constraint, sky ? 1.f : 0.f) : 0.f;
                        float strict =
                            sky ? float(p.depth > 1.5f * v.far) : 1.f / (1.f + sq(rel / .105f));
                        agree = (.2f + .8f * agree) * (1 - guard) + strict * guard;
                        total[1].add(clipped, shortLive * visible * kernel(d2, i ? .30f : .36f), sx, sy);
                        float safe[3];
                        for (int k = 0; k < 3; k++) {
                            float tolerance = .016f + .25f * (high[k] - low[k]);
                            float bounded = clamp(p.c[k], low[k] - tolerance, high[k] + tolerance);
                            safe[k] = p.c[k] + (bounded - p.c[k]) * guard;
                        }
                        total[2].add(safe, gate * agree * kernel(d2, .218f), sx, sy);
                        float box = clamp((.34f - std::abs(sx)) / .18f, 0.f, 1.f) *
                                    clamp((.34f - std::abs(sy)) / .18f, 0.f, 1.f);
                        float weight = box + .035f * kernel(d2, .36f);
                        total[3].add(safe, gate * weight * agree, sx, sy);
                    }
                float z = g.depth >= 1.5f * v.far
                              ? 1.f
                              : (v.far - v.near * v.far / g.depth) / (v.far - v.near);
                float scale = v.zx * (2 * (px + .5f) / w - 1) + v.zy * (1 - 2 * (py + .5f) / h) +
                              v.zz * (z - 1) + v.zw;
                depth = z >= 1 ? 2 * v.far : g.depth * scale;
                float active = max(0.f, 1 - g.reaction);
                shortLive *= .80f * active * min(1.f, 4 * best);
                live *= (speed < .002f ? .999f : .927f) * active;
                if (i && speed >= .002f)
                    live *= min(1.f, 12 * best);
                if (scale <= 0.f)
                    break;
                live *= 1 - .42f * constraint;
                shortLive *= 1 - .40f * constraint;
                ax += flow > 0 ? fx / flow : g.mx;
                ay += flow > 0 ? fy / flow : g.my;
            }
            for (int j = 0; j < 4; j++) {
                const auto &s = total[j];
                for (int k = 0; k < 3; k++)
                    out[3 * j + k] = std::pow(clamp(s.rgb[k] / s.total, 0.f, 1.f), 1.f / (.82f * 2.2f));
            }
            for (int j = 0; j < 2; j++) {
                const auto &s = total[2 + j];
                out[16 + 4 * j] = s.dx / s.total * 3.f;
                out[17 + 4 * j] = s.dy / s.total * 3.f;
                out[18 + 4 * j] = std::sqrt(s.squares) / s.total;
                out[19 + 4 * j] = std::sqrt(max(0.f, s.var / s.total - sq(s.rgb[1] / s.total))) * 5.f;
            }
        }
    return 0;
} catch (const std::exception &) {
    // 临时栈的长度或分配失败由调用方报告，异常不得穿过外部函数边界。
    return -1;
}

// 保留原有入口。采样方式在编译时确定，完整窗口无需在每个像素内切换模式。
extern "C" int gather(int w, int h, int n, const Pixel **frames, const Pose *pose, float *out) {
    return collect<false>(w, h, n, frames, pose, out);
}

extern "C" int gather_sparse(int w, int h, int n, const Pixel **frames, const Pose *pose, float *out) {
    return collect<true>(w, h, n, frames, pose, out);
}
