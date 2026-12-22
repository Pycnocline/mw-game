#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
toolchain="$(rustc -vV | tr -d '\r')"
echo "$toolchain"
if [[ -n "${1:-}" ]] && ! grep -Fqx "host: $1" <<<"$toolchain"; then
    echo "预期构建目标为 $1，请核对执行环境。" >&2
    exit 1
fi
# 调试信息占目标目录的大头，全部测试编完会写满容器运行器的盘，CI 上关掉。
if [[ -n "${CI:-}" ]]; then export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0; fi
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
bash ../tools/verify_server.sh target/debug/mw-network
