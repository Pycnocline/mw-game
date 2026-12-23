# 离屏画质样本与时域重建

跟踪 #2301 的数据与离线原型。开发机用项目自己的材质、网格、天气和运动通道渲染，默认桌面端不编译这个包。没有模型加载、推理库或服务端改动。只允许用这里生成的训练画面拟合，禁止将对照结果或验收景观用作监督。

#2687 的[两条超分路线](offline/paired/README.md)在同一批画面上训练和评分。小场景的 `--extra` 切换另一组四处布景。训练时可加 `--paired` 为甲导出同帧通用图，缺少该输出即停止。训练目录仍不保存自研对照。原有命令、默认画面和八景导出方式不变。

## 生成与复现

使用干净的源码检出，每次换提交重新构建、重新生成。下列命令在仓库根目录启动。把数据集、模型和报告留在仓库外，生成前预留空间。小样本可先用 464×256，评测较细的边缘应提高分辨率、帧数和种子数。

```sh
cd client
data=/tmp/reconstruction-data
cargo run --locked --profile ci-test -p mw-lab-reconstruction -- "$data" train all 2301 464x256 8 4
cargo run --locked --profile ci-test -p mw-lab-reconstruction -- "$data" validation all 2301 464x256 8 4
cargo test --locked -p mw-lab-reconstruction
cargo test --locked -p mw-lab-reconstruction --test capture -- --ignored
```

参数依次为输出目录、分组、场景、基础种子、输出宽高、连续帧数、每像素参考样本数。帧数 2 到 10000，输出宽高为至少 256 的偶数。输入为每边一半，高档光影，开启线性亮度和测光，关闭锐化。参考使用 2×2 或 4×4 格点，每边上限 8192，同时受设备限制。参考画面不加抖动、不走时域或多重采样。先在高分辨率完整绘制同一时刻，再以单精度对每个窗口像素内的线性亮度取平均。草叶、水面和生物在两遍中取相同时间。屏幕空间效果和贴图层级可能随绘制分辨率变化。

| 场景 | 检查内容 |
| --- | --- |
| `meadow` | 日间草木、远树、来回走动的生物 |
| `rain` | 雨雾、水面、雨滴与反应遮罩 |
| `workshop` | 室内灯、窗、重复的机器阵列 |
| `turn` | 夜间灯路、快速转头和遮挡变化 |

`all` 遍历四处。基础种子是 61 位非负整数，完整种子最高位区分训练和验证，其下两位按表中顺序标识场景。两组的布局、时间、机位不同。多次换基础种子可扩充样本。一条序列固定每秒 60 帧，第一帧重置曝光和历史。每帧只从帧号和序列参数计算场景。

## 离线模型的训练与验证数据

在采样数之后追加 `--motion`，基础种子除以 4 的余数 0、1、2、3 分别对应静止、原速的 20%、原速、原速的 65%。`--stress` 使用相同的速度分组，沿新加的一排立柱横移，最多 64 帧，避免穿过房间。调速只作用于相机，生物、草叶和水面仍按原速度运动。不带开关时沿用原有的往复路径。新开关只用于内置小场景，不影响八景。

以下从 `client` 目录启动。各组按单独的数据根目录读入，高采样序列只用于验证，横移训练和横移验证使用不同种子和路径。

```sh
out=$(mktemp -d)
capture_pairs() {
  cargo run --locked --profile ci-test -p mw-lab-reconstruction -- "$@"
}
for seed in 2352 2353 2354 2355; do
  capture_pairs "$out/data" train all "$seed" 464x256 32 4 --motion || exit 1
done
for seed in 2582 2583; do
  capture_pairs "$out/extra" train all "$seed" 464x256 32 4 --stress || exit 1
done
capture_pairs "$out/long" train all 2912 464x256 64 4 --motion || exit 1
for seed in 2400 2401 2402; do
  capture_pairs "$out/data" validation all "$seed" 464x256 32 4 --motion || exit 1
done
for seed in 3216 3218; do
  capture_pairs "$out/unseen" validation all "$seed" 640x360 24 16 --motion || exit 1
done
capture_pairs "$out/side" validation all 2562 464x256 32 4 --stress
```

## 独立验收

继续使用上一节的 `out`。沿用[固定八景](../../../docs/guides/lighting-vistas.md)的载入、天气和机位。用本次构建新生成的存档，导出器核对种子、目录、机位和预设，不能识别手工改过的方块。使用经典材质包，不要设置机位、天气、材质或画质覆盖。以下在 `client` 目录执行，生成两个独立序列，均从首帧开始计分。静止序列只固定相机，风仍在吹。末帧时刻沿用截图工具，走动为 −65/60 秒，静止为 0 秒。两组均使用 4 个参考样本。

```sh
data="$out/vistas"
worlds=$(mktemp -d)
cargo run --locked --profile ci-test -p mw-showcase -- --out "$worlds" --vista all
for world in "$worlds"/*; do
  MW_VISTA="$world" MW_SIZE=464x256 MW_GLOW=1 MW_STEPS=32 MW_VISTA_PAIRS="$data" \
    cargo run --locked --profile ci-test -p mw-desktop --features reconstruction -- --snapshot "$worlds/unused.png" --high || exit 1
done
cd ..
```

开启导出时只写样本，不写普通截图。输入、参考和对照都在界面之前取得。验证集与验收集在同一帧共用抖动、深度、运动、颜色、遮罩和输入曝光，两条现有算法各自维护历史。通用算法不受支持时缺少对应文件；发生意外回退时终止该序列，防止把同一算法记两次。

完整的训练、评测和同帧检查命令见[离线超分实验](offline/README.md)。

## 文件格式 v1

每段写在 `分组/场景/完整种子-路径/`，不覆盖已有目录。逐帧子目录从 `0000` 开始。完成后才发布 `manifest.json`，中断后换目录重做。清单记录导出时的源码提交、工作树是否有改动、命令参数、相关环境变量、设备、尺寸、参考采样数和逐帧相机参数。工作树不干净或沿用旧二进制时，仅凭提交号无法复现。

像素从左上开始逐行紧密存储，小端、通道交错。每个输出像素约需 16.25 字节，带对照时约 32.25 字节。写入 1920×1080 的八景双路径各 24 帧，原始数据约 24 GiB。

| 文件 | 尺寸与语义 |
| --- | --- |
| `color.rgba16f` | 绘制尺寸，线性场景颜色 |
| `depth.f32` | 绘制尺寸，近 0 远 1 |
| `motion.rg16f` | 绘制尺寸，当前指向上一帧，按宽高归一化，不含抖动 |
| `reactive.r8` | 绘制尺寸，无符号字节除以 255，越大越不应保留历史 |
| `reference.rgb32f` | 输出尺寸，线性高采样监督目标 |
| `own.rgba16f`、`general.rgba16f` | 输出尺寸，线性对照。配对训练时仅后者可作甲的输入 |

清单的 `jitter` 以绘制像素为单位，右下为正。取样位置为绘制像素中心减去抖动。`reprojection` 为列主序，输入第三分量为深度减一。`exposure` 在本帧后处理更新之前读回，首帧为 1。离线网络只接触可用输入，普通模式只在验证或验收时写入对照。曝光由自研路径测光得到，所有评分共用同一个曝光标量。

## 设计依据与边界

- 参考 2022 年分类引导时域超采样研究的权重混合思路。这里用深度、运动和反应遮罩约束历史，再由小网络给实测样本分配权重。训练只使用本项目的高采样图。
- 2026 年预印本（arXiv 2610.15752）指出时间损失可能鼓励直接复制历史。这里分开处理绘制网格和输出网格，训练时比较对参考的残差变化。评测时另查真实变化区域的颜色偏差和同帧画面。
- 当前实验不决定默认算法。必须同时检查两组八景、连续帧、界面逐像素一致性和真机成本。权重的归属、授权和分发位置仍待确认。
