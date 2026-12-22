#!/usr/bin/env bash
# 缓存编译结果前调用，只留外部依赖。本仓库的包（名字都以 mw 开头）每次重新编译，
# 缓存小，也不会把旧的自家代码带进新版本。参数为若干目标目录。
set -euo pipefail
for target in "$@"; do
    [[ -d "$target" ]] || continue
    while IFS= read -r release; do
        rm -rf "$release/incremental" "$release/examples"
        find "$release" -maxdepth 1 -type f -delete
        for sub in deps .fingerprint build; do
            [[ -d "$release/$sub" ]] || continue
            find "$release/$sub" -mindepth 1 -maxdepth 1 \
                \( -name 'mw-*' -o -name 'mw_*' -o -name 'libmw_*' \) -exec rm -rf {} +
        done
    done < <(find "$target" -type d -name release -prune)
done
