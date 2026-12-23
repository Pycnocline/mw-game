# 双路线对照的离屏采集

这是 #2687 的采集步骤。两路共用同一批低分颜色、引导通道和高采样参考。甲额外读取同帧通用超分图，乙不读取。训练监督只取 `reference.rgb32f`。验证、八景和常速留出组均不进训练。

## 准备独立目录和可执行文件

从干净检出的仓库根目录开始，以下命令在同一个 Bash 会话依次执行。使用可运行通用超分的图形设备和经典材质包。先取消已有的截图模式、机位、天气、材质和画质覆盖。采集数据约 9 GiB，后续训练图块约 5.3 GiB，另需编译及导出对比图的空间。若临时分区不足，把 `mktemp` 模板移到仓库外的其他磁盘。

```bash
set -euo pipefail
repo=$(git rev-parse --show-toplevel)
test "$PWD" = "$repo"
test -z "$(git status --porcelain)"
out=$(mktemp -d /tmp/reconstruction-2687.XXXXXXXX)
offline="$repo/client/lab/reconstruction/offline"
export out offline
git rev-parse HEAD > "$out/engine"
printf '采集目录 %s\n' "$out"
export CARGO_TARGET_DIR="$out/target" XDG_CACHE_HOME="$out/cache"
export LP_NUM_THREADS=3
(
  cd "$repo/client"
  cargo build --locked --profile ci-test -p mw-lab-reconstruction \
    -p mw-showcase -p mw-desktop --features mw-desktop/reconstruction
)
bin="$CARGO_TARGET_DIR/ci-test"
capture_for_comparison() (
  cd "$repo/client"
  "$bin/mw-lab-reconstruction" "$@"
)
```

全程保持同一提交和设备。每条序列完成后才写入 `manifest.json`，采集器拒绝覆盖。中断后使用新目录重做，不能把残缺的段当作完整的数据集。

## 可选的采集速度复核

分别导出 4 段、每段 16 帧。每组用 64 除以实际经过的秒数，得到每秒导出的输入与参考对数。这里包含场景初始化、两遍渲染、读回和写盘。单独放置的这两组不用于训练或评分。

```bash
time capture_for_comparison "$out/bench/old" train all 5202 464x256 16 4 --motion
time capture_for_comparison "$out/bench/paired" train all 5202 464x256 16 4 --motion --paired
```

## 训练和独立验证

`all` 一次采集四处小场景。`--extra` 选择林间花圃、雨港、装配厅和水上回廊，沿用四个场景标识。训练专用的 `--paired` 增加 `general.rgba16f`，缺少通用输出时停止，训练目录不保存 `own.rgba16f`。按下列顺序保留各命令的开关，读取端会核对清单中的参数。

```bash
for seed in 5300 5301 5302; do
  capture_for_comparison "$out/samples" train all "$seed" 464x256 32 4 --motion --paired
done
capture_for_comparison "$out/samples" train all 5303 464x256 32 4 --stress --paired
for seed in 5312 5313; do
  capture_for_comparison "$out/samples" train all "$seed" 464x256 32 4 --motion --paired --extra
done
for seed in 5314 5315; do
  capture_for_comparison "$out/samples" train all "$seed" 464x256 32 4 --stress --paired --extra
done

capture_for_comparison "$out/samples" validation all 5400 464x256 24 16 --motion
capture_for_comparison "$out/samples" validation all 5402 464x256 24 16 --stress
capture_for_comparison "$out/samples" validation all 5412 464x256 24 16 --motion --extra
capture_for_comparison "$out/samples" validation all 5414 464x256 24 16 --stress --extra
```

训练共 32 段，8 段静止、24 段走动，合计 1024 帧。独立验证共 16 段，静止与横移各 8 段，合计 384 帧。二者分别写入 `samples/train` 和 `samples/validation`。验证及以下两组均需同时有通用和自研输出。

## 八个验收景观

使用本次构建生成的原装景观。每景从空历史分别采集静止和走动各 32 帧，参考每像素 4 个样本。共 16 段、512 帧。`--snapshot` 选择离屏入口，配对导出时只写序列。

```bash
(
  cd "$repo/client"
  "$bin/mw-showcase" --out "$out/worlds" --vista all
  for scene in golden-village lamp-room red-headland moon-cove \
               lantern-pond dawn-meadow rain-valley misty-river; do
    MW_VISTA="$out/worlds/$scene" MW_SIZE=464x256 MW_GLOW=1 MW_STEPS=32 \
      MW_VISTA_PAIRS="$out/vistas" "$bin/mw-game" --snapshot "$out/unused.png" --high
  done
)
```

## 常速留出组

这组单独使用 512 × 288，两个种子均沿常速路径，每段 24 帧，每像素 16 个参考样本。共 8 段、192 帧，保存在 `hold/validation`。冻结两路参数后再查看结果，不与前面 464 × 256 的验证组混算。

```bash
(
  export LP_NUM_THREADS=2
  capture_for_comparison "$out/hold" validation all 5602 512x288 24 16 --motion
  capture_for_comparison "$out/hold" validation all 5614 512x288 24 16 --motion --extra
)
```

## 选定窗口后的额外复核

固定模型和推理窗口后，另取四个种子，在 576 × 320 重采静止与常速路径各 8 段。保持相同的渲染版本和设备。不要用这组挑选窗口、检查点或算法。

```bash
(
  export LP_NUM_THREADS=2
  for seed in 5700 5702; do
    capture_for_comparison "$out/confirm" validation all "$seed" 576x320 24 16 --motion
  done
  for seed in 5712 5714; do
    capture_for_comparison "$out/confirm" validation all "$seed" 576x320 24 16 --motion --extra
  done
)
```

## 核对采集范围

在评分前核对提交、清单数量、帧数和每帧的基线通道。沿用上面的 `out` 绝对路径，后续评测读取 `$out/samples`、`$out/vistas`、`$out/hold` 和 `$out/confirm` 四个根目录。

```bash
test -z "$(git status --porcelain)"
test "$(git rev-parse HEAD)" = "$(cat "$out/engine")"
python3 -B - "$out" <<'PY'
import json
from pathlib import Path
import sys

root = Path(sys.argv[1])
engine = (root / "engine").read_text().strip()
for group, count, frames in [
    ("samples/train", 32, 32), ("samples/validation", 16, 24),
    ("vistas/vista", 16, 32), ("hold/validation", 8, 24),
    ("confirm/validation", 16, 24),
]:
    files = list((root / group).glob("*/*/manifest.json"))
    if len(files) != count:
        raise SystemExit(f"{group} 只找到 {len(files)} 段，预期 {count} 段")
    for file in files:
        m = json.loads(file.read_text(encoding="utf-8"))
        if m["engine"] != engine or m["dirty"] or len(m["frames"]) != frames:
            raise SystemExit(f"版本或帧数不符 {file}")
        train = group == "samples/train"
        if m["split"] != Path(group).name or m.get("paired", False) != train:
            raise SystemExit(f"分组或采集开关不符 {file}")
        for i in range(frames):
            d = file.parent / f"{i:04d}"
            if not (d / "general.rgba16f").is_file() or (d / "own.rgba16f").exists() == train:
                raise SystemExit(f"对照通道不符 {d}")
    print(group, count, "段", count * frames, "帧")
PY
```
