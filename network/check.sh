#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
toolchain="$(rustc -vV | tr -d '\r')"
echo "$toolchain"
if [[ -n "${1:-}" ]] && ! grep -Fqx "host: $1" <<<"$toolchain"; then
    echo "预期构建目标为 $1，请核对执行环境。" >&2
    exit 1
fi
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
bash ../tools/verify_server.sh target/debug/mw-network
