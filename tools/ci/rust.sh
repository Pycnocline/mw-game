#!/usr/bin/env bash
# 快检使用一个工作区的工具链。仅将后续步骤需要的环境变量写到标准输出。
set -euo pipefail
cd "$(dirname "$0")/../.."
case "${1:?workspace}" in
    client)
        # 桌面打包才需要额外的跨平台目标。显式指定版本避免目录覆盖再次安装。
        version=$(python3 -c 'import tomllib; print(tomllib.load(open("client/rust-toolchain.toml", "rb"))["toolchain"]["channel"])')
        ;;
    root|network) version=1.85.1 ;;
    *) echo "未知工作区 $1" >&2; exit 2 ;;
esac
shift
args=()
for component in "$@"; do args+=(--component "$component"); done
rustup toolchain install "$version" --profile minimal --no-self-update "${args[@]}" >&2
echo "RUSTUP_TOOLCHAIN=$version"

# 仅对快检使用工具链内的快速链接器，客户端、服务端和根工作区遵循同一规则。
if [[ $(uname -s) == Linux && $(uname -m) == x86_64 ]]; then
    bin=$(rustc +"$version" --print sysroot)/lib/rustlib/x86_64-unknown-linux-gnu/bin/gcc-ld
    if [[ -x "$bin/ld.lld" ]]; then
        echo "PATH=$bin:$PATH"
        echo "RUSTFLAGS=${RUSTFLAGS:+$RUSTFLAGS }-C link-arg=-fuse-ld=lld"
    fi
fi
