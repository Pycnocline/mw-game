"""世界放置规则的独立参考实现：散列与高度模型。

按 Issue #1669 与 docs/design/world/late-placement.md 的规则用 Python 重写，不调用 Rust 实现，
也不读取其输出。散列常量取自公开的 splitmix64 算法定义。
"""

M64 = (1 << 64) - 1
SEA_LEVEL = 62


def mix64(z):
    z = (z + 0x9E3779B97F4A7C15) & M64
    z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & M64
    z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & M64
    return z ^ (z >> 31)


def hash3(seed, purpose, x, y, z, version=1):
    """用途与版本打包进高 32 位与低 32 位，坐标按补码并入。"""
    h = mix64((seed & M64) ^ ((purpose << 32) | version))
    h = mix64(h ^ (x & M64))
    h = mix64(h ^ (y & M64))
    return mix64(h ^ (z & M64))


def hash2(seed, purpose, x, z):
    return hash3(seed, purpose, x, 0, z)


def below(h, n):
    return (h * n) >> 64


def rotl(h, k):
    return ((h << k) | (h >> (64 - k))) & M64


def roll(seed, salt, a, b, c):
    """0..=9999 的判定值。"""
    return below(hash3(seed, salt, a, b, c), 10000)


def height_model(name):
    """固定的整数高度模型，Rust 测试里按同样公式实现。"""
    if name == "flat70":
        return lambda x, z: 70
    if name == "terrace":
        return lambda x, z: 58 + ((x // 5) * 3 + (z // 7) * 5) % 17
    if name == "gentle":
        return lambda x, z: 64 + ((x + z) // 24) % 4
    raise ValueError(name)
