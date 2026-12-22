#!/usr/bin/env bash
# 滚动测试版的两段发布：先在草稿里收齐产物，全部成功后才替换公开的 nightly。
#   release.sh stage <草稿名> <提交号>    删除不完整的旧草稿并新建本次草稿，发布说明读 notes.md
#   release.sh publish <草稿名> <提交号>  旧版改名为 nightly-previous，草稿公开为 nightly
# 保证：任何时刻至少有一套完整版本公开可下载（首次发布除外）。公开失败时旧版换回 nightly，
# 完整草稿保留。新版确认可读且产物齐全后，才删除旧版和其他草稿。
# 人工恢复：在发布页编辑保留下来的草稿或 nightly-previous，把标签改为 nightly 并发布。
# 需要有发布写权限的 gh 登录。
set -euo pipefail
mode="${1:?用法：release.sh stage|publish <草稿名> <提交号>}"
staging="${2:?缺少草稿名}"
sha="${3:?缺少提交号}"
short="${sha::8}"
wait_step="${RELEASE_WAIT:-10}"
# 发布页上单独附一份许可证全文，压缩包内另有一份。
licenses="$(cd "$(dirname "$0")/../.." && pwd)/THIRD_PARTY_LICENSES.txt"
required=(
    mw-nightly-windows-x64.zip
    mw-nightly-linux-x64.tar.gz
    mw-nightly-macos-arm64.zip
    mw-server-windows-x64.zip
    mw-server-linux-x64.tar.gz
    mw-server-macos-arm64.zip
    mw-wiki.zip
)

retry() {
    local n
    for n in 1 2 3; do
        "$@" && return 0
        sleep $((n * wait_step))
    done
    "$@"
}

# 每行“是否草稿 标签”。查询失败直接退出，不能把查不到当成不存在。
releases() {
    retry gh release list --limit 100 --json tagName,isDraft --jq '.[] | "\(.isDraft) \(.tagName)"'
}
public() {
    local list
    list="$(releases)" || exit 1
    grep -qxF "false $1" <<<"$list"
}
complete() {
    local names need
    names="$(retry gh release view "$1" --json assets --jq '.assets[].name')" || return 2
    for need in "${required[@]}"; do
        grep -qxF "$need" <<<"$names" || return 1
    done
}
# 本次版本是否已经公开且完整。请求超时但服务端已成功时靠它识别。
published() {
    public nightly || return 1
    [[ "$(gh release view nightly --json targetCommitish --jq .targetCommitish)" == "$sha" ]] &&
        complete nightly
}
drafts() {
    releases | sed -n 's/^true \(nightly-staging-.*\)$/\1/p'
}
# 草稿名末尾是运行号。只有确认那次运行已经结束才可以删它的草稿；查不到按仍在运行处理。
finished() {
    local status
    status="$(gh api "repos/{owner}/{repo}/actions/runs/${1##*-}" --jq .status 2>/dev/null)" || return 1
    [[ "$status" == completed ]]
}
# 两轮可以同时编。公开版已经是本提交的后代时，本轮作废，不能用旧的盖新的。
superseded() {
    local current relation
    public nightly || return 1
    current="$(retry gh release view nightly --json targetCommitish --jq .targetCommitish)" || exit 1
    [[ "$current" != "$sha" ]] || return 1
    relation="$(retry gh api "repos/{owner}/{repo}/compare/$sha...$current" --jq .status)" || exit 1
    [[ "$relation" == ahead ]]
}
# 只能在没有公开发布占用该标签时调用，否则那个发布会变回草稿。
drop_tag() {
    gh api -X DELETE "repos/{owner}/{repo}/git/refs/tags/$1" >/dev/null 2>&1 || true
}
cleanup() {
    local old list
    if public nightly-previous; then
        gh release delete nightly-previous --cleanup-tag --yes || echo "旧版清理失败，下次再清。" >&2
    fi
    list="$(drafts)" || return 0
    for old in $list; do
        finished "$old" || continue
        gh release delete "$old" --yes || echo "草稿 $old 清理失败。" >&2
    done
}
restore() {
    if public nightly-previous && ! public nightly; then
        drop_tag nightly
        retry gh release edit nightly-previous --tag nightly --draft=false --prerelease || true
        if public nightly; then
            drop_tag nightly-previous
        fi
    fi
    echo "公开新版失败。旧版仍可下载，完整草稿 $staging 保留在发布页。" >&2
    exit 1
}

case "$mode" in
stage)
    # 已结束的运行留下的不完整草稿来自失败或取消；完整的留作恢复用，运行中的不碰。
    list="$(drafts)"
    for old in $list; do
        found=0
        complete "$old" || found=$?
        # 只删确认缺产物的草稿，查询出错（2）时保留。
        if [[ $found == 1 ]] && finished "$old"; then gh release delete "$old" --yes; fi
    done
    gh release create "$staging" --draft --prerelease --target "$sha" \
        --title "测试版 $(date -u +%Y-%m-%d) ($short)" --notes-file notes.md
    retry gh release upload "$staging" "$licenses" --clobber
    ;;
publish)
    if published; then
        cleanup
        exit 0
    fi
    if superseded; then
        echo "公开版已经比本次提交新，丢弃本次草稿 $staging。"
        gh release delete "$staging" --yes
        exit 0
    fi
    complete "$staging" || {
        echo "草稿产物不齐，保留上一版。" >&2
        exit 1
    }
    if public nightly; then
        if public nightly-previous; then
            gh release delete nightly-previous --cleanup-tag --yes
        fi
        gh release edit nightly --tag nightly-previous || true
        if public nightly; then
            echo "旧版改名失败，原样保留。" >&2
            exit 1
        fi
    fi
    drop_tag nightly
    for n in 1 2 3 4; do
        gh release edit "$staging" --tag nightly --target "$sha" --draft=false --prerelease || true
        if published; then
            cleanup
            exit 0
        fi
        public nightly && break
        sleep $((n * wait_step))
    done
    restore
    ;;
*)
    echo "未知子命令：$mode" >&2
    exit 1
    ;;
esac
