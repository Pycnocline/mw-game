"""只从本项目的 train 序列从零拟合时域超分滤波权重。"""

import argparse
import json
from pathlib import Path

import numpy as np

from dataset import clips
from network import Adam, Model
from temporal import render, samples


def train(root, weights, *, seed=2301, epochs=8, samples_per_frame=8192, rate=0.01):
    """按种子重排整段序列。段内按时间前进，不把参考画面喂给下一帧。"""
    if min(epochs, samples_per_frame) < 1 or not 0 < rate <= 1:
        raise ValueError("轮数、采样数须为正，学习率须在 (0,1] 内")
    if weights.exists():
        raise FileExistsError(weights)
    sequences = clips(root, "train")
    rng = np.random.default_rng(seed)
    model = Model(rng)
    optimizer = Adam(model, rate)
    config = dict(seed=seed, epochs=epochs, samples_per_frame=samples_per_frame,
                  rate=rate, sequences=[s.label for s in sequences], numpy=np.__version__)
    config.update(sequences[0].source)
    for epoch in range(epochs):
        losses = []
        rng.shuffle(sequences)
        for clip in sequences:
            previous = None
            frames = clip.meta["frames"]
            for i in range(len(frames)):
                frame = clip.inputs(i)
                target = clip.target(i).reshape(-1, 3)
                indices = rng.choice(len(target), min(len(target), samples_per_frame), replace=False)
                batch = samples(frame, previous, indices)
                loss, gradients = model.gradients(*batch, target[indices])
                if not np.isfinite(loss):
                    raise ValueError("训练数值溢出")
                # 留存更新前的预测，下一帧不会间接读到本帧的监督目标。
                if i + 1 < len(frames) and not frames[i + 1]["reset"]:
                    previous = frame, render(model, frame, previous)
                else:
                    previous = None
                optimizer.update(gradients)
                losses.append(loss)
        print(json.dumps(dict(epoch=epoch + 1, train_mse=float(np.mean(losses)))), flush=True)
    model.save(weights, config)


def main():
    """命令行训练入口。"""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("data", type=Path, help="含序列清单的数据根目录")
    parser.add_argument("weights", type=Path, help="新权重文件，放在仓库外")
    parser.add_argument("--epochs", type=int, default=8)
    parser.add_argument("--seed", type=int, default=2301)
    parser.add_argument("--samples", type=int, default=8192, help="每帧不放回采样数上限")
    parser.add_argument("--rate", type=float, default=0.01)
    args = parser.parse_args()
    train(args.data, args.weights, seed=args.seed, epochs=args.epochs,
          samples_per_frame=args.samples, rate=args.rate)


if __name__ == "__main__":
    main()
