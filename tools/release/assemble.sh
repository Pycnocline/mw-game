#!/usr/bin/env bash
# 把分开编译的可执行文件交给 package.sh。参数为下载目录，里面每个编译任务一个子目录。
set -euo pipefail
in="${1:?缺少下载目录}"
exe=""
[[ "$RUNNER_OS" != Windows ]] || exe=".exe"
for pair in EXE:mw-game SRV:mw-network MCP:mw-mcp INSPECTOR:mw-inspector; do
    name="${pair#*:}$exe"
    found=()
    for file in "$in"/*/"$name"; do
        [[ ! -f "$file" ]] || found+=("$file")
    done
    if [[ ${#found[@]} != 1 ]]; then
        echo "$name 应有 1 份，实际 ${#found[@]} 份" >&2
        exit 1
    fi
    # 上传下载不保留执行位。
    chmod +x "${found[0]}"
    echo "${pair%:*}=${found[0]}" >> "$MW_OUTPUT"
done
