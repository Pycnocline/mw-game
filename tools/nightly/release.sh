#!/usr/bin/env bash
# 滚动测试版的两段发布：先在草稿里收齐产物，全部成功后才替换公开的 nightly。
#   release.sh stage <草稿名> <提交号>    清理历史草稿并新建本次草稿，发布说明读 notes.md
#   release.sh publish <草稿名> <提交号>  删除旧的 nightly，把草稿改名为 nightly 并公开
# 需要有发布写权限的 gh 登录。任一步失败时草稿保留在发布页。
set -euo pipefail
mode="${1:?用法：release.sh stage|publish <草稿名> <提交号>}"
staging="${2:?缺少草稿名}"
sha="${3:?缺少提交号}"
short="${sha::8}"

retry() {
    local n
    for n in 1 2 3; do
        "$@" && return 0
        sleep $((n * 10))
    done
    "$@"
}

case "$mode" in
stage)
    # 同一并发组一次只跑一个，遗留的草稿都来自失败或取消的运行。
    gh release list --limit 100 --json tagName,isDraft \
        --jq '.[] | select(.isDraft and (.tagName | startswith("nightly-staging-"))) | .tagName' |
        while read -r old; do
            gh release delete "$old" --yes
        done
    gh release create "$staging" --draft --prerelease --target "$sha" \
        --title "测试版 $(date -u +%Y-%m-%d) ($short)" --notes-file notes.md
    ;;
publish)
    # 先确认草稿和三个平台的包都在，再动旧版。
    names="$(gh release view "$staging" --json assets --jq '.assets[].name')"
    for need in mw-nightly-windows-x64.zip mw-nightly-linux-x64.tar.gz mw-nightly-macos-universal.zip; do
        grep -qxF "$need" <<<"$names" || {
            echo "草稿缺少 $need，保留上一版。" >&2
            exit 1
        }
    done
    # 首次发布时还没有 nightly，删除失败可以忽略；删除出错则下一步改名会失败。
    gh release delete nightly --cleanup-tag --yes || true
    retry gh release edit "$staging" --tag nightly --target "$sha" --draft=false --prerelease
    ;;
*)
    echo "未知子命令：$mode" >&2
    exit 1
    ;;
esac
