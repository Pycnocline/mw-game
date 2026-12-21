#!/usr/bin/env bash
# 按档案优化（PGO）训练：只在正式版前的候选版（RC）构建里使用，滚动版与 PR 检查不跑。
#
# 用法：bash tools/release/pgo.sh <client|server> <输出目录>
# 结果：最后一行打印合并后的档案路径（原生路径格式），供 RUSTFLAGS=-Cprofile-use=<路径> 使用。
#
# 原则：
#   - 训练只用无界面场景（CI 运行器没有显卡）：世界生成与流式加载、真实游戏帧、展示世界的工厂与物流、服务端黑盒收发。
#   - 训练与最终构建必须在同一个工作区里做，函数名才对得上；因此客户端与服务端各训练一次。
#   - 训练构建单独放在临时目录，不污染 target 缓存；显式指定 --target，构建脚本与宏不被插桩。
#   - 档案数据与平台相关，所以三个平台各在本平台收数据。macOS 通用包的两半共用 Apple 芯片的档案。
set -euo pipefail

kind="${1:-}"
out="${2:-}"
if [[ "$kind" != client && "$kind" != server ]] || [[ -z "$out" ]]; then
    echo "用法: bash tools/release/pgo.sh <client|server> <输出目录>" >&2
    exit 1
fi

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
mkdir -p "$out"
out="$(cd "$out" && pwd)"
raw="$out/raw"
rm -rf "$raw" "$out/merged.profdata"
mkdir -p "$raw"

# 原生路径：Windows 下 rustc 不认 Git Bash 的 /d/a/... 写法。
native() {
    if command -v cygpath > /dev/null 2>&1; then cygpath -m "$1"; else printf '%s' "$1"; fi
}

if [[ "$kind" == client ]]; then ws="$root/client"; else ws="$root/network"; fi
cd "$ws"

# 档案合并工具必须与该工作区的编译器同版本（客户端与服务端的工具链不同）。
rustup component add llvm-tools > /dev/null
host="$(rustc -vV | sed -n 's/^host: //p')"
sysroot="$(rustc --print sysroot)"
profdata="$sysroot/lib/rustlib/$host/bin/llvm-profdata"
[[ -x "$profdata" || -x "$profdata.exe" ]] || { echo "找不到 llvm-profdata: $profdata" >&2; exit 1; }

# MW_PGO_TARGET_DIR 供本地反复调试复用编译结果；CI 不设，用完即删。
if [[ -n "${MW_PGO_TARGET_DIR:-}" ]]; then
    gen="$MW_PGO_TARGET_DIR"
    mkdir -p "$gen"
else
    gen="$(mktemp -d)"
    trap 'rm -rf "$gen"' EXIT
fi
export CARGO_TARGET_DIR="$gen"
export RUSTFLAGS="-Cprofile-generate=$(native "$raw")"
export LLVM_PROFILE_FILE="$(native "$raw")/%p-%m.profraw"
bin="$gen/$host/release"
exe=""
[[ "$host" == *windows* ]] && exe=".exe"

step() { echo "== PGO 训练：$*" >&2; }

if [[ "$kind" == client ]]; then
    cargo build --release --locked --target "$host" -p mw-play --example load_bench --example mem_slope \
        -p mw-showcase --bin mw-showcase --example mega_probe
    # 世界生成、地形流式加载、连续探索（含多线程与冷热缓存）。
    step "加载与探索"
    "$bin/examples/load_bench$exe" --mode headless --runs 3 --explore-secs 20 --threads 2 \
        --radius 4 --radius-v 3 --unpaced > /dev/null
    # 真实游戏帧与被动生物。
    step "游戏帧"
    "$bin/examples/mem_slope$exe" --ticks 600 > /dev/null
    # 工业与物流是 CPU 大头：展示世界生成器在真实游戏里搭起运转的工厂、物流、调度、发电与反应堆分区，
    # 探针再读同一份存档，按帧推进万级以内的设备，覆盖工业求解、管网与供电。
    step "展示世界工厂"
    show="$(mktemp -d)"
    "$bin/mw-showcase$exe" --out "$show/show" --mega 3000 --run-ms 30000 > /dev/null
    step "展示世界帧推进"
    "$bin/examples/mega_probe$exe" --world "$show/show/world" --threads 2 --fps 60 \
        --warmup 60 --frames 300 --radius-h 6 --radius-v 3 > /dev/null
    rm -rf "$show"
else
    cargo build --release --locked --target "$host" --bin mw-network --example publish_curve
    step "联机发布"
    "$bin/examples/publish_curve$exe" --steps 10 > /dev/null
    # 真实服务端进程的黑盒收发；脚本等它正常退出，档案才会写出。
    step "服务端黑盒"
    bash "$root/tools/verify_server.sh" "$bin/mw-network$exe" > /dev/null
fi

count="$(find "$raw" -name '*.profraw' | wc -l | tr -d ' ')"
[[ "$count" -gt 0 ]] || { echo "训练没有产生任何档案数据" >&2; exit 1; }
"$profdata" merge -o "$out/merged.profdata" "$raw"
rm -rf "$raw"
echo "== 合并 $count 份原始数据" >&2
native "$out/merged.profdata"
