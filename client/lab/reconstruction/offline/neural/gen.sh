#!/bin/sh
# 按种子录游戏真实世界的序列并压缩。同一提交、同一种子得到同一批画面。
# 先在 client/ 下：cargo build --locked --profile ci-test -p mw-desktop --features reconstruction
# 用法：MW_BIN=mw-game 路径 [PY=python] sh gen.sh 起始种子 结束种子 步长 输出目录 [临时目录]
# 训练用 1001–1600，验证用 9001 起（不参与训练）。每个种子 5 段、每段 24 帧，约 600 MB。
here=$(cd "$(dirname "$0")" && pwd)
client=$(cd "$here/../../../.." && pwd)
s=$1
tmp=${5:-/tmp/raw}
cd "$client" || exit 1
while [ "$s" -le "$2" ]; do
  [ "$(df --output=avail -BG /tmp | tail -1 | tr -dc 0-9)" -lt 8 ] && { echo 磁盘不足; break; }
  MW_DATASET="$tmp/$s" MW_SEED="$s" MW_DATASET_SPOTS=5 MW_STEPS=24 \
    timeout 900 "$MW_BIN" --high --snapshot "$tmp/unused.png" >"$tmp-$s.log" 2>&1 || echo "采样失败 $s"
  "${PY:-python3}" "$here/pack.py" "$tmp/$s" "$4" || echo "压缩失败 $s"
  s=$((s + $3))
done
echo 完成
