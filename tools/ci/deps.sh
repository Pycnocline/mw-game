#!/usr/bin/env bash
# 在独立运行器中写缓存之前只清除本地包，避免上传源码编译产物、测试和示例。
# 直接读取已锁定的包列表，涵盖工作区外的路径依赖，无需下载其他平台的依赖。
set -euo pipefail
cd "$(dirname "$0")/../.."
case "${1:?workspace}" in
    root) ;;
    client|network) cd "$1" ;;
    *) echo "未知工作区 $1" >&2; exit 2 ;;
esac
# 指定包后默认只清理调试配置。基准工作流需要显式传入发布配置。
case "${2:-debug}" in
    debug) set -- ;;
    release) set -- --release ;;
    *) echo "未知构建配置 $2" >&2; exit 2 ;;
esac
python3 - "$@" <<'PY'
import subprocess
import sys
import tomllib

with open("Cargo.lock", "rb") as lock:
    local = [p for p in tomllib.load(lock)["package"] if "source" not in p]
if not local:
    raise SystemExit("缺少本地包，拒绝清理")
specs = [f"--package={p['name']}" for p in local]
subprocess.run(["cargo", "clean", "--locked", "--offline", *sys.argv[1:], *specs], check=True)
PY
du -sh target
