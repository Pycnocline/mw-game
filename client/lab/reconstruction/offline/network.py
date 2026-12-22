"""逐像素小网络。仅学习滤波权重，重投影与硬失效条件留在网络外。"""

import json

import numpy as np


SHAPES = ((9, 12), (12,), (12, 3), (3,))


class Model:
    """9 个特征、12 个隐藏单元、3 个归一化权重。"""

    def __init__(self, rng):
        self.params = [rng.normal(0, 0.25, s).astype(np.float32) if len(s) == 2
                       else np.zeros(s, np.float32) for s in SHAPES]

    def _forward(self, features, colors, prior):
        first, b1, second, b2 = self.params
        hidden = np.tanh(features @ first + b1)
        logits = hidden @ second + b2
        logits += np.log(np.maximum(prior, 1e-30))
        logits[prior == 0] = -np.inf
        weights = np.exp(logits - logits.max(axis=1, keepdims=True))
        weights /= weights.sum(axis=1, keepdims=True)
        return np.einsum("ij,ijk->ik", weights, colors), hidden, weights

    def predict(self, features, colors, prior):
        """预测颜色是非负权重的加权平均。失效的历史权重严格为零。"""
        return self._forward(features, colors, prior)[0]

    def gradients(self, features, colors, prior, target):
        """只对当前帧的 RGB 均方误差求导。历史来自模型本身，跨帧停止求导。"""
        out, hidden, weights = self._forward(features, colors, prior)
        error = out - target
        delta = np.einsum("ik,ijk->ij", error, colors - out[:, None, :])
        delta *= weights * (2 / error.size)
        back = (delta @ self.params[2].T) * (1 - hidden**2)
        return (error**2).mean(), (features.T @ back, back.sum(0),
                                  hidden.T @ delta, delta.sum(0))

    def save(self, file, config):
        """把训练配置、版本、纯数值参数写入新文件，不覆盖现有权重。"""
        with file.open("xb") as output:
            np.savez(output, *self.params, version=1, config=json.dumps(config))

    @classmethod
    def load(cls, file):
        """只接受当前布局的有限数值，禁用对象反序列化。"""
        with np.load(file, allow_pickle=False) as data:
            if data["version"].item() != 1:
                raise ValueError("权重版本不符")
            model = cls(np.random.default_rng(0))
            for i, shape in enumerate(SHAPES):
                p = data[f"arr_{i}"]
                if p.shape != shape or p.dtype != np.float32 or not np.isfinite(p).all():
                    raise ValueError(f"参数 {i} 类型、尺寸或数值错误")
                model.params[i] = p
            return model, json.loads(data["config"].item())


class Adam:
    """一阶和二阶矩均作偏差修正，每帧更新一次。"""

    def __init__(self, model, rate):
        self.rate = rate
        self.params = model.params
        self.step = 0
        self.m = [np.zeros_like(p) for p in self.params]
        self.v = [np.zeros_like(p) for p in self.params]

    def update(self, gradients):
        """按当前批的梯度原地更新参数。"""
        self.step += 1
        for p, m, v, g in zip(self.params, self.m, self.v, gradients, strict=True):
            m[:] = 0.9 * m + 0.1 * g
            v[:] = 0.999 * v + 0.001 * g**2
            mean = m / (1 - 0.9**self.step)
            square = v / (1 - 0.999**self.step)
            p -= self.rate * mean / (np.sqrt(square) + 1e-8)
