"""按渲染器的像素中心约定取样，将可用的当前样本和历史交给网络。"""

import numpy as np


def _bilinear(image, x, y):
    """像素中心在半整数处。返回双线性值及四个样本的颜色界。"""
    h, w = image.shape[:2]
    x, y = np.clip(x - 0.5, 0, w - 1), np.clip(y - 0.5, 0, h - 1)
    i, j = x.astype(np.intp), y.astype(np.intp)
    u, v = np.minimum(i + 1, w - 1), np.minimum(j + 1, h - 1)
    fx, fy = (x - np.floor(x))[:, None], (y - np.floor(y))[:, None]
    a, b, c, d = image[j, i], image[j, u], image[v, i], image[v, u]
    color = (a * (1 - fx) + b * fx) * (1 - fy) + (c * (1 - fx) + d * fx) * fy
    return color, np.minimum.reduce((a, b, c, d)), np.maximum.reduce((a, b, c, d))


def _distance(frame, x, y):
    near, far = frame.info["near"], frame.info["far"]
    depth = frame.depth[y, x]
    return near * far / (near + (1 - depth) * (far - near))


def _recall(frame, previous, x, y, i, j):
    before, output = previous
    h, w = frame.depth.shape
    width, height = frame.display
    mx, my = frame.motion[j, i].T
    # 历史输出未抖动，历史深度则在上一帧的绘制网格上。
    ox, oy = x + mx * width, y + my * height
    jx, jy = frame.info["jitter"]
    px, py = before.info["jitter"]
    qx = (i.astype(np.float32) + 0.5 - jx) + mx * w + px
    qy = (j.astype(np.float32) + 0.5 - jy) + my * h + py
    valid = ((0 <= ox) & (ox < width) & (0 <= oy) & (oy < height)
             & (0 <= qx) & (qx < w) & (0 <= qy) & (qy < h))
    u = np.clip(qx, 0, w - 1).astype(np.intp)
    v = np.clip(qy, 0, h - 1).astype(np.intp)
    # 以静止世界估算上一帧的轴向距离。独立运动物体可能因此保守地丢掉历史。
    row = np.asarray(frame.info["reprojection"], np.float32)[3::4]
    nx = (i.astype(np.float32) + 0.5) * (2 / w) - 1
    ny = 1 - (j.astype(np.float32) + 0.5) * (2 / h)
    d = frame.depth[j, i]
    scale = nx * row[0] + ny * row[1] + (d - 1) * row[2] + row[3]
    expected = scale * _distance(frame, i, j)
    same = np.abs(_distance(before, u, v) - expected) <= expected * 0.04 + 0.02
    was_sky = before.depth[v, u] >= 1
    valid &= (scale > 0) & np.where(d >= 1, was_sky, ~was_sky & same)
    old = _bilinear(output, ox, oy)[0]
    ratio = frame.info["exposure"] / before.info["exposure"]
    if ratio != 1:
        # 将压缩域中的历史换到当前曝光，避免亮度变化被网络误认成运动。
        base = old ** 2.2
        old = (base * ratio / (1 + base * (ratio - 1))) ** (1 / 2.2)
    return old, valid


def samples(frame, previous, indices):
    """返回指定输出像素的特征、三路颜色候选和各自的先验权重。"""
    h, w = frame.depth.shape
    width, height = frame.display
    y, x = np.divmod(indices, width)
    x, y = x.astype(np.float32) + 0.5, y.astype(np.float32) + 0.5
    jx, jy = frame.info["jitter"]
    rx, ry = x * (w / width) + jx, y * (h / height) + jy
    i = np.clip(rx, 0, w - 1).astype(np.intp)
    j = np.clip(ry, 0, h - 1).astype(np.intp)
    fresh = frame.rgb[j, i]
    soft, lo, hi = _bilinear(frame.rgb, rx, ry)
    reactive = frame.reactive[j, i]
    old, valid = soft, np.zeros(len(i), bool)
    if previous is not None and not frame.info["reset"]:
        old, valid = _recall(frame, previous, x, y, i, j)
        old = np.where((valid & (reactive < 1))[:, None], np.clip(old, lo, hi), soft)

    dx = np.abs(rx - i.astype(np.float32) - 0.5) * (width / w)
    dy = np.abs(ry - j.astype(np.float32) - 0.5) * (height / h)
    # 抖动点确实落在输出像素内时才提高最近样本的起始权重。
    hit = np.clip((0.7 - dx) / 0.4, 0, 1) * np.clip((0.7 - dy) / 0.4, 0, 1)
    mx, my = frame.motion[j, i].T
    speed = np.hypot(mx * width, my * height)
    trust = valid * (1 - reactive)
    features = np.column_stack((dx, dy, hit, (hi - lo).mean(1), reactive,
                                speed / (speed + 1), trust,
                                np.abs(old - soft).mean(1), np.abs(fresh - soft).mean(1)))
    prior = np.column_stack((hit + 0.03, np.full_like(hit, 0.35), 1.4 * trust))
    return features, np.stack((fresh, soft, old), axis=1), prior


def render(model, frame, previous):
    """分批推理，临时特征占用不随图像大小增加。"""
    width, height = frame.display
    rgb = np.empty((width * height, 3), dtype=np.float32)
    for start in range(0, len(rgb), 65536):
        indices = np.arange(start, min(start + 65536, len(rgb)))
        rgb[indices] = model.predict(*samples(frame, previous, indices))
    return rgb.reshape(height, width, 3)
