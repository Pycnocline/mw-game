#!/usr/bin/env bash
# 单独的服务端压缩包：解压即可开服。由 package.sh 调用，从仓库根目录运行。
# 参数为成品目录名、构建记录。复用 package.sh 的 SRV 与 MW_OUTPUT。
set -euo pipefail
d="${1:?缺少成品目录}"
mkdir -p "$d"
# 开源库要求随副本附版权与许可声明。
cp THIRD_PARTY_LICENSES.txt "$d/第三方许可证.txt"
cp tools/release/开服说明.txt "$d/"
printf '%s\n' "$2" > "$d/BUILD.txt"
if [[ "$RUNNER_OS" == Windows ]]; then
    cp "$SRV" "$d/mw-server.exe"
    7z a -tzip "$d.zip" "./$d" > /dev/null
    echo "server_asset=$d.zip" >> "$MW_OUTPUT"
else
    cp "$SRV" "$d/mw-server"
    chmod +x "$d/mw-server"
    if [[ "$RUNNER_OS" == macOS ]]; then
        ditto -c -k --keepParent "$d" "$d.zip"
        echo "server_asset=$d.zip" >> "$MW_OUTPUT"
    else
        tar czf "$d.tar.gz" "$d"
        echo "server_asset=$d.tar.gz" >> "$MW_OUTPUT"
    fi
fi
