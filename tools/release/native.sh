#!/usr/bin/env bash
# 两个发版入口共用。各阶段单独执行，档案优化参数不会带进其他工作区。
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."

# 两个架构交给同一次调度，共用宿主侧的宏、构建脚本与编译并发预算。
native() {
    local workspace="$1" name="$2" target="$3"
    shift 3
    if [[ "$RUNNER_OS" == macOS ]]; then
        local arm=aarch64-apple-darwin intel=x86_64-apple-darwin
        (cd "$workspace" && cargo build --release --locked "$@" --target "$arm" --target "$intel")
        binary="$target/$name-universal"
        lipo -create -output "$binary" "$target/$arm/release/$name" "$target/$intel/release/$name"
        codesign --force --sign - "$binary"
    else
        (cd "$workspace" && cargo build --release --locked "$@")
        binary="$target/release/$name"
        if [[ "$RUNNER_OS" == Windows ]]; then binary+=.exe; fi
    fi
}

case "${1:?缺少发版步骤}" in
test)
    # client 的工具链文件会安装该工作区声明的格式化和静态检查组件。
    cd client
    if [[ "$RUNNER_OS" != Windows ]]; then cargo fmt --all -- --check; fi
    cargo clippy --workspace --all-targets --locked -- -D warnings
    # Windows 运行器上多个离屏渲染器并行时测试进程会段错误，测试改为逐个运行。
    if [[ "$RUNNER_OS" == Windows ]]; then export RUST_TEST_THREADS=1; fi
    cargo test --workspace --locked --release
    ;;
client)
    if [[ -n "${PGO_CLIENT:-}" ]]; then export RUSTFLAGS="-Cprofile-use=$PGO_CLIENT"; fi
    # 时间线录制默认不编译，只有滚动版的工作流会打开。
    trace=()
    if [[ "${MW_TRACE:-}" == 1 ]]; then trace=(--features trace); fi
    native client mw-game client/target -p mw-desktop ${trace[@]+"${trace[@]}"}
    smoke_dir="$(mktemp -d)"
    trap 'rm -rf "$smoke_dir"' EXIT
    MW_SAVE_DIR="$smoke_dir" "$binary" --smoke
    test -s "$smoke_dir/logs/game.log"
    if [[ -d "$smoke_dir/crashes" && -n "$(ls -A "$smoke_dir/crashes")" ]]; then
        echo "冒烟测试产生非预期崩溃报告" >&2
        ls -la "$smoke_dir/crashes" >&2
        exit 1
    fi
    echo "EXE=$binary" >> "$MW_OUTPUT"
    ;;
inspector)
    # 引擎调试器窗口，只随滚动版。
    native client mw-inspector client/target -p mw-inspector
    echo "INSPECTOR=$binary" >> "$MW_OUTPUT"
    ;;
server)
    if [[ -n "${PGO_SERVER:-}" ]]; then export RUSTFLAGS="-Cprofile-use=$PGO_SERVER"; fi
    if [[ "$RUNNER_OS" == macOS ]]; then rustup target add x86_64-apple-darwin; fi
    native network mw-network network/target
    bash tools/verify_server.sh "$binary"
    echo "SRV=$binary" >> "$MW_OUTPUT"
    ;;
mcp)
    # 服务端与辅助工具使用相同的根工具链。能复用时由编译器按指纹复用依赖。
    native . mw-mcp network/target -p mw-mcp --target-dir network/target
    echo "MCP=$binary" >> "$MW_OUTPUT"
    ;;
*) echo "未知发版步骤 $1" >&2; exit 1 ;;
esac
