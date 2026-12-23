#!/usr/bin/env bash
# 从仓库根目录调用，参数为成品目录、随包说明文件、构建记录。
set -euo pipefail
d="${1:?缺少成品目录}"
mkdir -p "$d/assets/packs"
cp -r assets/packs/default assets/packs/modern "$d/assets/packs/"
cp -r assets/fonts "$d/assets/"
# 开源库要求随副本附版权与许可声明。
cp THIRD_PARTY_LICENSES.txt "$d/第三方许可证.txt"
cp "$2" "$d/"
cp docs/guides/devtools.md "$d/开发者工具说明.md"
printf '%s\n' "$3" > "$d/BUILD.txt"
if [[ "$RUNNER_OS" == Windows ]]; then
    cp "$MCP" "$d/mw-mcp.exe"
    cp "$EXE" "$d/mw-game.exe"
    cp "$SRV" "$d/mw-network.exe"
    if [[ -n "${INSPECTOR:-}" ]]; then cp "$INSPECTOR" "$d/mw-inspector.exe"; fi
    if [[ -n "${AGENT:-}" ]]; then cp "$AGENT" "$d/mw-agent.exe"; fi
    7z a -tzip "$d.zip" "./$d" > /dev/null
    echo "asset=$d.zip" >> "$MW_OUTPUT"
else
    cp "$MCP" "$d/mw-mcp"
    cp "$EXE" "$d/mw-game"
    cp "$SRV" "$d/mw-network"
    chmod +x "$d/mw-game" "$d/mw-network" "$d/mw-mcp"
    if [[ -n "${INSPECTOR:-}" ]]; then
        cp "$INSPECTOR" "$d/mw-inspector"
        chmod +x "$d/mw-inspector"
    fi
    if [[ -n "${AGENT:-}" ]]; then
        cp "$AGENT" "$d/mw-agent"
        chmod +x "$d/mw-agent"
    fi
    if [[ "$RUNNER_OS" == macOS ]]; then
        ditto -c -k --keepParent "$d" "$d.zip"
        echo "asset=$d.zip" >> "$MW_OUTPUT"
    else
        tar czf "$d.tar.gz" "$d"
        echo "asset=$d.tar.gz" >> "$MW_OUTPUT"
    fi
fi
# 只开服的人下载这个小包，不用带上整个游戏。
server="${1#mw-}"
bash tools/release/server_package.sh "mw-server-${server#nightly-}" "$3"
