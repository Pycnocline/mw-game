#!/usr/bin/env bash
set -euo pipefail

# Windows 的 Git Bash 会把以 / 开头的参数（如 "/give stone 4"）改写成磁盘路径。
# 只豁免 /give 开头的参数；其余路径参数仍要转换成原生路径，否则服务端与脚本看到的不是同一个文件。
export MSYS2_ARG_CONV_EXCL='/give'

if [[ $# -ne 1 ]]; then
    echo "用法: bash tools/verify_server.sh <MW_NETWORK_BIN>" >&2
    exit 1
fi

BIN="$1"
if [[ ! -x "$BIN" && ! -f "$BIN" ]]; then
    echo "找不到可执行文件: $BIN" >&2
    exit 1
fi
case "$BIN" in
    /*|?:/*|?:\\*) ;;
    *) BIN="$(pwd)/$BIN" ;;
esac

WORK="$(mktemp -d)"
SERVER_PID=""
cleanup() {
    if [[ -n "$SERVER_PID" ]] && kill -0 "$SERVER_PID" 2>/dev/null; then
        kill "$SERVER_PID" 2>/dev/null || true
        wait "$SERVER_PID" 2>/dev/null || true
    fi
    rm -rf "$WORK"
}
trap cleanup EXIT

DEMO="$WORK/demo"
LOGS="$WORK/logs"
STOP="$WORK/stop.flag"
WRONG_PIN="0000000000000000000000000000000000000000000000000000000000000000"

demo_out="$("$BIN" init-demo "$DEMO" | tr -d '\r')"
DEMO_PIN="$(printf '%s\n' "$demo_out" | awk '$1 == "DEMO" && $2 == "SPKI-SHA256" { print $3 }')"
if [[ ${#DEMO_PIN} -ne 64 ]]; then
    echo "init-demo 输出异常: $demo_out" >&2
    exit 1
fi

start_server() {
    local ready_file="$1"
    rm -f "$ready_file" "$STOP"
    MW_LOG_DIR="$LOGS" "$BIN" live 127.0.0.1:0 auto "$DEMO/id" \
        --world "$DEMO/save" --access "$DEMO/access" --stop-file "$STOP" \
        >"$ready_file" 2>"$WORK/server.err" &
    SERVER_PID=$!
    local i=0
    while [[ $i -lt 200 ]]; do
        if grep -q '^READY ' "$ready_file" 2>/dev/null; then
            break
        fi
        if ! kill -0 "$SERVER_PID" 2>/dev/null; then
            cat "$WORK/server.err" >&2 || true
            echo "服务端提前退出" >&2
            exit 1
        fi
        sleep 0.05
        i=$((i + 1))
    done
    READY_LINE="$(head -n 1 "$ready_file" | tr -d '\r')"
    ADDR="$(printf '%s\n' "$READY_LINE" | awk '$1 == "READY" { print $2 }')"
    PIN="$(printf '%s\n' "$READY_LINE" | awk '$1 == "READY" && $4 == "SPKI-SHA256" { print $5 }')"
    if [[ -z "$ADDR" || "$PIN" != "$DEMO_PIN" ]]; then
        echo "READY 行或指纹不匹配: $READY_LINE (expected $DEMO_PIN)" >&2
        exit 1
    fi
}

stop_server() {
    printf 'stop\n' >"$STOP"
    local rc=0 waited=0
    # 最多等 60 秒，避免服务端不退出时整个作业挂死。
    while kill -0 "$SERVER_PID" 2>/dev/null; do
        if [[ $waited -ge 600 ]]; then
            cat "$WORK/server.err" >&2 || true
            echo "服务端收到停止信号后 60 秒仍未退出" >&2
            exit 1
        fi
        sleep 0.1
        waited=$((waited + 1))
    done
    wait "$SERVER_PID" || rc=$?
    SERVER_PID=""
    if [[ $rc -ne 0 ]]; then
        cat "$WORK/server.err" >&2 || true
        echo "服务端未正常退出，退出码: $rc" >&2
        exit 1
    fi
}

# 第一轮：探测、错指纹拒绝、场景读取、幂等放置与优雅停机。
start_server "$WORK/ready1"
[[ "$("$BIN" probe "$ADDR" quic "$WORK/p1" --pin "$PIN" | tr -d '\r')" == "PONG Quic" ]]
[[ "$("$BIN" probe "$ADDR" tcp "$WORK/p1" --pin "$PIN" | tr -d '\r')" == "PONG Tcp" ]]
if "$BIN" probe "$ADDR" quic "$WORK/bad" --pin "$WRONG_PIN" >/dev/null 2>&1; then
    echo "错误指纹未被拒绝" >&2
    exit 1
fi
s1="$("$BIN" scene "$ADDR" tcp "$WORK/p1" --pin "$PIN" \
    --table "$DEMO/names" --ticket "$DEMO/ticket" 1 0 0 0 | tr -d '\r')"
grep -q 'blocks=1' <<<"$s1"
# 放置要消耗背包里的物品：先经服务端命令通道给自己发一块石头。
g1="$("$BIN" command "$ADDR" quic "$WORK/p1" --pin "$PIN" \
    --ticket "$DEMO/ticket" 20 "/give stone 4" | tr -d '\r')"
grep -q 'outcome=Applied' <<<"$g1"
p1="$("$BIN" place "$ADDR" quic "$WORK/p1" --pin "$PIN" \
    --ticket "$DEMO/ticket" 10 2 3 4 base:stone | tr -d '\r')"
grep -q 'placements=1' <<<"$p1"
p1_dup="$("$BIN" place "$ADDR" tcp "$WORK/p1" --pin "$PIN" \
    --ticket "$DEMO/ticket" 10 2 3 4 base:stone | tr -d '\r')"
grep -q 'placements=1' <<<"$p1_dup"
stop_server

LOG_FILE="$LOGS/logs/server.log"
if [[ ! -s "$LOG_FILE" ]]; then
    echo "缺少或为空: $LOG_FILE" >&2
    exit 1
fi
grep -q "$PIN" "$LOG_FILE"
grep -q 'boundary save completed' "$LOG_FILE"
if [[ -d "$LOGS/crashes" ]] && [[ -n "$(ls -A "$LOGS/crashes")" ]]; then
    echo "检测到非预期崩溃报告:" >&2
    ls -la "$LOGS/crashes" >&2
    exit 1
fi

# 第二轮：同目录重启，验证 SPKI 指纹不变、方块持久化与跨重启 OpId 幂等。
start_server "$WORK/ready2"
s2="$("$BIN" scene "$ADDR" tcp "$WORK/p2" --pin "$PIN" \
    --table "$DEMO/names" --ticket "$DEMO/ticket" 2 0 0 0 | tr -d '\r')"
grep -q 'blocks=2' <<<"$s2"
p_dup2="$("$BIN" place "$ADDR" tcp "$WORK/p2" --pin "$PIN" \
    --ticket "$DEMO/ticket" 10 2 3 4 base:stone | tr -d '\r')"
grep -q 'placements=1' <<<"$p_dup2"
g2="$("$BIN" command "$ADDR" quic "$WORK/p2" --pin "$PIN" \
    --ticket "$DEMO/ticket" 21 "/give stone 4" | tr -d '\r')"
grep -q 'outcome=Applied' <<<"$g2"
p2="$("$BIN" place "$ADDR" quic "$WORK/p2" --pin "$PIN" \
    --ticket "$DEMO/ticket" 11 2 2 4 base:stone | tr -d '\r')"
grep -q 'placements=2' <<<"$p2"
stop_server

echo "OK verify_server.sh pin=$PIN"
