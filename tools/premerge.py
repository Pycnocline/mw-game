#!/usr/bin/env python3
"""合并前按最新主干再检查一次，防止两个各自通过的 PR 先后合入后主干编译不过。

用法：python3 -B tools/premerge.py PR号 [--merge]

PR 的检查跑在当时的主干上，等它跑完，主干往往又进了好几个提交。这里把 PR 合到此刻的主干上，
在固定的临时工作目录里跑结构检查、废弃旧名检查和受影响工作区的 cargo check（含测试与示例），
PR 动了着色器时再校验一遍内置着色器。只用本机，不占 CI。
基本检查已经全绿的 PR 只编它编不到的包：和主干新改动有交叉的、间接依赖 PR 改动的（tools/ci/crossing.py）。
检查期间主干又动了就接着查，增量编译很快。--merge 时通过后立即按查过的提交 squash 合入。

退出码：0 可以合；1 合起来有问题；2 现在不能合（冲突、检查没过、PR 已关）；3 主干自己就编译不过。
"""

import argparse
import json
import os
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "ci"))

import basic  # noqa: E402
import crossing  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
TREE = ROOT / "target" / "premerge"
MAX_ROUNDS = 6
CODE = (".rs", ".toml", ".lock", ".json", ".wgsl", ".txt")
# 三个工作区都会用到的目录和文件。
SHARED = {"crates", "apps", "assets", "fixtures", ".cargo", "Cargo.toml", "Cargo.lock"}
WORKSPACES = {"root": ".", "client": "client", "network": "network"}


def run(*args, cwd=ROOT, check=True):
    done = subprocess.run(args, cwd=cwd, capture_output=True, text=True)
    if check and done.returncode:
        sys.exit(f"命令失败：{' '.join(args)}\n{done.stderr.strip()}")
    return done


def git(*args, cwd=ROOT, check=True):
    return run("git", *args, cwd=cwd, check=check).stdout.strip()


def api(repo, path):
    return json.loads(run("gh", "api", f"repos/{repo}/{path}").stdout)


def repo_name():
    """从 origin 地址取“所有者/仓库”。"""
    parts = git("remote", "get-url", "origin").rstrip("/").removesuffix(".git").replace(":", "/").split("/")
    return "/".join(parts[-2:])


def workspaces(moved, own):
    """主干新动的文件和 PR 自己的文件合起来要查哪些工作区。PR 没动代码就不用编译。

    PR 的检查不再编译，这里是合入前唯一的一道编译，主干没动也要查。

    根工作区的包被另外两个工作区引用，所以动了根就全查。
    """
    sides = [[f for f in files if f.endswith(CODE)] for files in (moved, own)]
    if not sides[1]:
        return []
    names = {f.split("/", 1)[0] for f in sides[0] + sides[1]}
    if names & SHARED:
        return ["root", "client", "network"]
    # 客户端和服务端的测试互相引用，改一边也查另一边。
    return ["client", "network"] if names & {"client", "network"} else []


def shaders_touched(own):
    """PR 动了着色器。cargo check 看不出 WGSL 对不对，要单独校验。"""
    return any(f.endswith(".wgsl") for f in own)


# 这些任务改到只在版本标签上跑（#2554、#2557）。旧 PR 上被取消或失败的记录不再拦合并。
RETIRED = {"clippy", "play-tests", "格式与静态检查", "测试与回放", "network", "check", "生成并验证展示世界",
           "windows-x64", "arm64-v8a", "x86_64", "从空手到铁器"}


def not_green(runs):
    """返回没有通过的检查。一个检查都没有也算没过。"""
    if not runs:
        return ["还没有检查"]
    latest = {}
    for item in sorted(runs, key=lambda r: r["started_at"] or ""):
        latest[item["name"]] = item  # 重跑过的只看最后一次。
    good = {"success", "neutral", "skipped"}
    return [f"{n}（{r['conclusion'] or r['status']}）" for n, r in latest.items() if r["conclusion"] not in good and n.split(" (")[0] not in RETIRED]


def unchecked(runs):
    """PR 提交上没有任何基本检查记录：开得早、之后没再推送的 PR。"""
    return not any(r["name"].startswith("基本检查") for r in runs)


def split_red(waiting, known):
    """分出按别处已知的红放行的检查。只放行跑完且失败的，没跑完和取消的照样拦。"""
    red = [w for w in waiting if w.endswith("（failure）") and w[:-len("（failure）")] in known]
    return red, [w for w in waiting if w not in red]


def basic_check(names, base):
    """在合并结果上跑和 PR 基本检查同一套：改到的包的 clippy 和单元测试。"""
    for name in names:
        env = os.environ | {"CARGO_TARGET_DIR": str(ROOT / WORKSPACES[name] / "target"), "CARGO_TERM_COLOR": "never"}
        for step in ("lint", "test"):
            print(f"基本检查 {name} {step}", flush=True)
            done = subprocess.run([sys.executable, "-B", "tools/ci/basic.py", name, step, "--base", base],
                                  cwd=TREE, env=env, capture_output=True, text=True)
            if done.returncode:
                print((done.stdout + done.stderr).strip()[-6000:])
                return False
    return True


def fetch(number):
    git("fetch", "-q", "origin", "main", f"pull/{number}/head:refs/premerge/{number}", "--force")
    return git("rev-parse", "origin/main"), git("rev-parse", f"refs/premerge/{number}")


def combine(main, head):
    """在临时工作目录里把 PR 合到主干上。冲突时返回 False。"""
    if not (TREE / ".git").exists():
        git("worktree", "prune")
        git("worktree", "add", "-q", "--detach", "--force", str(TREE), main)
    git("reset", "-q", "--hard", main, cwd=TREE)
    git("clean", "-qfd", cwd=TREE)
    who = ("-c", "user.name=premerge", "-c", "user.email=premerge@localhost")
    return run("git", *who, "merge", "-q", "--no-edit", head, cwd=TREE, check=False).returncode == 0


def narrow_base(repo, head, main_sha, fork):
    """CI 编过的主干位置：分叉点，或基本检查触发时的主干，取较新的那个。"""
    since = crossing.tested_from(api(repo, f"actions/runs?head_sha={head}&per_page=100")["workflow_runs"])
    if not since:
        return fork
    at = git("rev-list", "-1", "--first-parent", f"--before={since}", main_sha)
    newer = at and run("git", "merge-base", "--is-ancestor", fork, at, check=False).returncode == 0
    return at if newer else fork


def compile_check(name, packages=None):
    """编译错误和编译警告都算不过：CI 的静态分析把警告当错误。"""
    folder = WORKSPACES[name]
    select = [a for p in packages for a in ("-p", p)] if packages else ["--workspace"]
    env = os.environ | {"CARGO_TARGET_DIR": str(ROOT / folder / "target"), "CARGO_TERM_COLOR": "never"}
    done = subprocess.run(
        ["cargo", "check", *select, "--all-targets", "--locked"],
        cwd=TREE / folder, env=env, capture_output=True, text=True,
    )
    bad = done.returncode or re.search(r"^warning: (?!.*generated \d+ warning)", done.stderr, re.M)
    if bad:
        start = re.search(r"^(error|warning)", done.stderr, re.M)
        print(done.stderr[start.start() if start else 0:][:6000])
    return not bad


def shader_check():
    """校验内置着色器包，不用显卡。"""
    env = os.environ | {"CARGO_TARGET_DIR": str(ROOT / "client" / "target"), "CARGO_TERM_COLOR": "never"}
    done = subprocess.run(
        ["cargo", "test", "-q", "--locked", "-p", "mw-graphics", "--test", "builtin_shaders"],
        cwd=TREE / "client", env=env, capture_output=True, text=True,
    )
    if done.returncode:
        print((done.stdout + done.stderr).strip()[-6000:])
    return not done.returncode


def examine(names, shaders=False, narrow=None):
    """narrow 是 {工作区: 包}：只编这些，空表示不用编。"""
    for tool in ("tools/check_structure.py", "tools/check_retired_names.py"):
        done = run(sys.executable, "-B", tool, cwd=TREE, check=False)
        if done.returncode:
            print((done.stdout + done.stderr).strip()[-3000:])
            return False
    for name in names if narrow is None else narrow:
        packages = None if narrow is None else narrow[name]
        print(f"编译检查 {name} 工作区" + (f"：{' '.join(packages)}" if packages else ""), flush=True)
        if not compile_check(name, packages):
            return False
    if shaders:
        print("校验内置着色器", flush=True)
        return shader_check()
    return True


def find_culprit(main_sha, names, depth=10):
    """沿主干往回查，返回第一个让主干不过的提交；查了 depth 个还不过则返回 None。"""
    history = git("log", "--first-parent", f"-{depth + 1}", "--format=%H", main_sha).splitlines()
    for newer, older in zip(history, history[1:]):
        git("reset", "-q", "--hard", older, cwd=TREE)
        print(f"回查 {older[:10]}", flush=True)
        if examine(names):
            return git("log", "-1", "--format=%h %s", newer)
    return None


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("number", type=int, help="PR 号")
    parser.add_argument("--merge", action="store_true", help="通过后立即合入")
    parser.add_argument("--known-red", action="append", default=[], metavar="检查名",
                        help="主干上已经红、别处在修的检查：这次不拦合并（可重复）")
    args = parser.parse_args()
    repo = repo_name()

    pull = api(repo, f"pulls/{args.number}")
    if pull["state"] != "open":
        print("PR 不在打开状态")
        return 2
    seen = None
    for _ in range(MAX_ROUNDS):
        main_sha, head = fetch(args.number)
        if main_sha == seen:
            break
        runs = api(repo, f"commits/{head}/check-runs?per_page=100")["check_runs"]
        red, waiting = split_red(not_green(runs), args.known_red)
        if red:
            print("按别处已知的红放行：" + "、".join(red))
        if waiting:
            print("检查没有全部通过：" + "、".join(waiting))
            return 2
        if not combine(main_sha, head):
            print("和最新主干有冲突，先同步主干")
            return 2
        since = seen or git("merge-base", main_sha, head)
        moved = git("diff", "--name-only", since, main_sha).splitlines()
        own = git("diff", "--name-only", f"{main_sha}...{head}").splitlines()
        print(f"主干 {main_sha[:10]} 加 PR {head[:10]}", flush=True)
        names, shaders = workspaces(moved, own), shaders_touched(own)
        narrow = None
        if names and not red and not unchecked(runs):
            if not seen:
                since = narrow_base(repo, head, main_sha, since)
                moved = git("diff", "--name-only", "--no-renames", since, main_sha).splitlines()
            narrow = crossing.targets(moved, own, basic.packages(TREE), lambda f: (TREE / f).exists())
            if narrow is not None:
                shaders = shaders and shaders_touched(moved)
                print("只补编基本检查编不到的包" if narrow else "基本检查都编过、和主干新改动也没有交叉，不用重编", flush=True)
        passed = examine(names, shaders, narrow)
        if passed and unchecked(runs) and not basic_check(names, main_sha):
            print("合并结果的 clippy 或单元测试不过（这个提交没有跑过基本检查）")
            return 1
        if not passed:
            print("再查主干自己", flush=True)
            git("reset", "-q", "--hard", main_sha, cwd=TREE)
            if examine(names, shaders):
                print("主干没问题，合上这个 PR 就不行了：同步主干、修好再合")
                return 1
            print("主干自己就不过，不是这个 PR 的问题：等主干修好再合")
            culprit = find_culprit(main_sha, names)
            if culprit:
                print(f"从这个提交起不过：{culprit}")
            return 3
        seen = main_sha
    else:
        print("主干一直在动，最后一轮之后又有新提交；前面各轮都通过，仍可以合")

    command = ["gh", "api", "-X", "PUT", f"repos/{repo}/pulls/{args.number}/merge",
               "-f", "merge_method=squash", "-f", f"sha={head}"]
    if not args.merge:
        print("可以合：" + " ".join(command))
        return 0
    done = run(*command, check=False)
    print("已合入" if done.returncode == 0 else f"合入失败：{(done.stdout + done.stderr).strip()}")
    return 0 if done.returncode == 0 else 2


if __name__ == "__main__":
    sys.exit(main())
