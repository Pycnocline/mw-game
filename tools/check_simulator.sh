#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
toolchain="$(rustc -vV | tr -d '\r')"
echo "$toolchain"
if [[ -n "${1:-}" ]] && ! grep -Fqx "host: $1" <<<"$toolchain"; then
    echo "预期构建目标为 $1，请核对执行环境。" >&2
    exit 1
fi
# 第二个参数选择阶段：lint（格式与静态检查）、test（测试与回放），缺省全做。
stage="${2:-all}"
if [[ "$stage" == all || "$stage" == lint ]]; then
    cargo fmt --all -- --check
    cargo clippy --workspace --all-targets --locked -- -D warnings
fi
if [[ "$stage" == all || "$stage" == test ]]; then
    cargo test --workspace --locked
    cargo run --locked -p mw-simulator -- fixtures/orders/gear-v1.json
    cargo run --locked -p mw-simulator -- fixtures/orders/slow-press-v1.json
fi
