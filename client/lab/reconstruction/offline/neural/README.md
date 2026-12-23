# 用游戏真实世界训练两倍超分网络

跟踪 #2687。采样用游戏自己的世界生成、材质、昼夜和天气（`client/desktop` 的 `reconstruction` 开关），网络在开发机上用 CPU 训练。默认客户端和服务端不含模型和训练框架。权重与数据不进仓库。

## 生成数据

```sh
cd client
cargo build --locked --profile ci-test -p mw-desktop --features reconstruction
cd lab/reconstruction/offline/neural
# 训练种子 1001–1600，验证种子 9001 起。每个种子约 600 MB、约 1 分钟（软件渲染，4 核）。
MW_BIN=$PWD/../../../../target/ci-test/mw-game sh gen.sh 1001 1090 1 /tmp/data/train
MW_BIN=$PWD/../../../../target/ci-test/mw-game sh gen.sh 9001 9012 1 /tmp/data/val
```

每处随机挑地点、样板（院子、方块陈列、玻璃、机器、灯、水池）、时刻、天气和机位（静止、走动、横移、转头、快速甩头），输出 640×360、输入 320×180，参考每像素 4 样本，连带自研与通用两种结果。训练只把通用结果当“修正”路线的输入，监督只有高采样参考。

八个验收景观只用于评测：按[上级说明](../README.md)导出后用 `pack.py` 压缩。

## 网络与训练

`model.py` 是三层小 U 形网络，递归使用自己上一帧的输出。输出是历史、本帧 3×3 加权滤波、（修正路线的）通用结果三者按子像素加权的凸组合，不会凭空造出纹理。每个输入像素 11748 次乘加，参数 37852 个。

```sh
export OMP_NUM_THREADS=4
python3 -B train.py /tmp/data/train /tmp/correct.pt --route correct --steps 14000
(cd .. && sh build.sh)   # score.py 借用上级的指标实现
python3 -B score.py /tmp/data/vista --model correct=/tmp/correct.pt
python3 -B media.py /tmp/data/vista/lantern-pond-1-walk /tmp/media --model correct=/tmp/correct.pt --crop 0,180,160,120
python3 -B export_weights.py /tmp/correct.pt /tmp/mw-correct-unet-v1.mwnn
```

`--route scratch` 不读通用结果。`--width 8,16,24 --teacher 大网络.pt` 用蒸馏训缩小版（每输入像素 6244 次乘加）。中断后用 `--resume 检查点` 接着训。

## 首次结果（修正路线，2026-12-23）

225 段里取 160 段，14000 步，4 核 CPU 约两个小时。八景静止与走动 16 段平均（不参与训练）：

| 方法 | PSNR ↑（dB） | SSIM ↑ | 时间误差 ↓ | 清晰度误差 ↓ |
| --- | ---: | ---: | ---: | ---: |
| 修正网络 | 35.496 | 0.9333 | 0.00766 | 0.00941 |
| 自研 | 35.112 | 0.9251 | 0.00789 | 0.01029 |
| 通用 | 34.078 | 0.9058 | 0.00802 | 0.01116 |

缩小版（6000 步）在更新后的主干上重导的八景里为 35.451 / 0.9343 / 0.00737，同批大网络 35.651 / 0.9376 / 0.00720，自研 35.222 / 0.9294 / 0.00743。

限制：只在软件渲染、640×360、高档光影、2 倍超分上验证；目标显卡耗时与显存未测；通用算法目前只在 Vulkan 可用，修正路线因此也只能在 Vulkan 上跑。雾河静止仍落后自研约 0.4 dB。
