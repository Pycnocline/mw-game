// 同屏递推仅用于固定机位。输入是低分辨率的当前帧，状态按显示像素保存。
#include <algorithm>
#include <cmath>

using std::clamp;
inline float sq(float x) { return x * x; }
inline float kernel(float d, float sigma) { return std::exp(-.5f * d / sq(sigma)); }

struct Pixel {
    float c[3], mx, my, reaction;
};
struct Color {
    float c[3]{}, mass{};
    void add(const Pixel &p, float w) {
        mass += w;
        for (int k = 0; k < 3; k++)
            c[k] += p.c[k] * w;
    }
    float decay(float gate, float ratio) {
        float derivative = 1;
        if (mass > 0 && ratio != 1) {
            for (int k = 0; k < 3; k++) {
                float t = clamp(c[k] / mass, 0.f, 1.f);
                float denom = 1 + (ratio - 1) * std::pow(t, 1 / .82f);
                float factor = std::pow(ratio / denom, .82f);
                c[k] *= factor;
                if (k == 1)
                    derivative = factor / denom;
            }
        }
        for (float &v : c)
            v *= gate;
        mass *= gate;
        return derivative;
    }
    void write(float *out) const {
        for (int k = 0; k < 3; k++)
            out[k] = std::pow(clamp(c[k] / mass, 0.f, 1.f), 1.f / (.82f * 2.2f));
    }
};

// 保存窄核的加权偏移、权重平方和与绿色二阶矩，供融合器估计采样误差。
struct Moment : Color {
    float x{}, y{}, energy{}, green2{};
    void decay(float gate, float ratio) {
        float var = mass > 0 ? std::max(0.f, green2 / mass - sq(c[1] / mass)) : 0;
        gate = std::min(gate, 8.f / std::max(.01f, mass));
        float derivative = Color::decay(gate, ratio);
        green2 = mass > 0 ? mass * (var * sq(derivative) + sq(c[1] / mass)) : 0;
        x *= gate;
        y *= gate;
        energy *= gate * gate;
    }
    void add(const Pixel &p, float w, float dx, float dy) {
        Color::add(p, w);
        x += dx * w;
        y += dy * w;
        energy += w * w;
        green2 += w * sq(p.c[1]);
    }
    void stats(float *out) const {
        out[0] = 3 * x / mass;
        out[1] = 3 * y / mass;
        out[2] = std::sqrt(energy) / mass;
        out[3] = 5 * std::sqrt(std::max(0.f, green2 / mass - sq(c[1] / mass)));
    }
};

struct History {
    Moment narrow;
    Color box;
};
static_assert(sizeof(History) == 12 * sizeof(float));
static_assert(sizeof(Pixel) == 6 * sizeof(float));

extern "C" void step(int w, int h, float jx, float jy, float ratio, Pixel *frame, History *state,
                     float *out, bool reject) {
    for (int i = 0; i < w * h; i++) {
        auto &p = frame[i];
        p.mx *= w;
        p.my *= h;
        for (float &v : p.c)
            v = std::pow(v, 2.2f * .82f);
    }
    for (int y = 0; y < h * 2; y++)
        for (int x = 0; x < w * 2; x++, state++, out += 24) {
            float rx = (x + .5f) * .5f + jx, ry = (y + .5f) * .5f + jy;
            int px = clamp((int)rx, 0, w - 1), py = clamp((int)ry, 0, h - 1);
            int bx = (int)std::floor(rx - .5f), by = (int)std::floor(ry - .5f);
            auto &g = frame[py * w + px];
            float speed = std::sqrt(sq(g.mx) + sq(g.my));
            out[12] = 2 * (px + .5f - rx);
            out[13] = 2 * (py + .5f - ry);
            out[14] = speed / (speed + .45f);
            out[15] = g.reaction;
            float live = speed > .2f ? 0.f : (1 - g.reaction) * std::exp(-speed * 12.f);
            float gate = .999f * live;
            state->box.decay(std::min(gate, 8.f / std::max(.01f, state->box.mass)), ratio);
            state->narrow.decay(gate, ratio);
            History shown = *state;
            Color current;
            for (int l = 0; l < 2; l++)
                for (int k = 0; k < 2; k++) {
                    const auto &p = frame[clamp(by + l, 0, h - 1) * w + clamp(bx + k, 0, w - 1)];
                    float dx = bx + k + .5f - rx, dy = by + l + .5f - ry;
                    float d2 = dx * dx + dy * dy;
                    current.add(p, kernel(d2, .365f));
                    float box = clamp(.5f + (.25f - std::abs(dx)) / .18f, 0.f, 1.f) *
                                clamp(.5f + (.25f - std::abs(dy)) / .18f, 0.f, 1.f);
                    float a = kernel(d2, .218f), b = box + .035f * kernel(d2, .36f);
                    shown.narrow.add(p, a, dx, dy);
                    shown.box.add(p, b);
                    // 当前像素仍显示雨丝，只阻止高反应样本污染后续帧。
                    if (!reject || p.reaction < .8f) {
                        state->narrow.add(p, a, dx, dy);
                        state->box.add(p, b);
                    }
                }
            if (live == 0)
                *state = {};
            current.write(out);
            shown.narrow.write(out + 6);
            shown.box.write(out + 9);
            shown.narrow.stats(out + 16);
            std::copy(out + 16, out + 20, out + 20);
        }
}
