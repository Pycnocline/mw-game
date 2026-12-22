#!/usr/bin/env bash
# 只有主线玩法测试能创建缓存。只读任务未恢复缓存时，直接编译即可。
set -euo pipefail
cd "$(dirname "$0")/../../client"
case "${1:?缓存模式}" in
    read|write) mode="$1"; shift ;;
    *) echo "未知缓存模式 $1" >&2; exit 2 ;;
esac
dir="$HOME/.cache/sccache"
if [[ "$mode" == read && ! -d "$dir" ]]; then
    if [[ "$1" == test ]]; then
        exec python3 -B ../tools/ci/parallel_test.py --jobs 3 -- "${@:2}"
    fi
    exec cargo "$@"
fi
if ! command -v sccache >/dev/null; then
    if ! sudo apt-get install -y --no-install-recommends sccache; then
        sudo apt-get update
        sudo apt-get install -y --no-install-recommends sccache
    fi
fi
export RUSTC_WRAPPER=sccache SCCACHE_DIR="$dir" SCCACHE_CACHE_SIZE=750M
# 玩法测试里有限时用例，同时运行的程序少一些。
if [[ "$1" == test ]]; then
    python3 -B ../tools/ci/parallel_test.py --jobs 3 -- "${@:2}"
else
    cargo "$@"
fi
sccache --show-stats
