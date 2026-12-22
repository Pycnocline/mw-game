#!/usr/bin/env bash
# 滚动测试版的展示世界。核对不过只记录、报红，不拦发版；编译失败或没有生成出世界仍然失败。
#   showcase.sh build <提交号> <工作目录>   在仓库根目录运行，产出 mw-showcase-world.zip；
#                                           有未通过项时写 showcase-failures.txt（两者都在当前目录）
#   showcase.sh upload <草稿名>             上传压缩包，有未通过项时补进发布说明
set -euo pipefail
mode="${1:?用法：showcase.sh build|upload ...}"
root="$PWD"
name=mw-showcase-world
failures=showcase-failures.txt

case "$mode" in
build)
    sha="${2:?缺少提交号}"
    out="${3:?缺少工作目录}/showcase"
    rm -rf "$name" "$name.zip" "$failures"
    # 直接进入 client 使用其锁定工具链。编译单独做一步，失败即退出。
    (cd client && cargo build --release --locked -p mw-showcase)
    status=0
    (cd client && cargo run --release --locked -p mw-showcase -- --out "$out" --commit "$sha") |
        tee showcase.log || status=$?
    [[ -n "$(ls -A "$out/world" 2>/dev/null)" ]] || {
        echo "没有生成出展示世界。" >&2
        exit 1
    }
    mkdir -p "$name"
    cp -r "$out/world" "$name/展示世界"
    cp tools/nightly/README-展示世界.txt "$name/"
    echo "commit $sha" >"$name/BUILD.txt"
    if [[ -f "$out/ZONES.md" ]]; then
        cp "$out/ZONES.md" "$name/分区说明.md"
    fi
    if [[ $status != 0 ]]; then
        {
            echo "展示世界本次核对未全部通过，对应分区可能有问题："
            [[ -f "$out/ZONES.md" ]] || echo "- 生成中途出错，世界可能不完整，也没有分区说明。"
            { grep 'FAIL' showcase.log || echo "（没有 FAIL 行，见构建日志）"; } | head -n 30 | sed 's/^/- /'
        } >"$failures"
        cp "$failures" "$name/未通过项.txt"
        cat "$failures"
    fi
    zip -qr "$root/$name.zip" "$name"
    ;;
upload)
    staging="${2:?缺少草稿名}"
    gh release upload "$staging" "$name.zip" --clobber
    if [[ -f "$failures" ]]; then
        gh release view "$staging" --json body --jq .body >showcase-notes.md
        { echo; cat "$failures"; } >>showcase-notes.md
        gh release edit "$staging" --notes-file showcase-notes.md
    fi
    ;;
*)
    echo "未知子命令：$mode" >&2
    exit 1
    ;;
esac
