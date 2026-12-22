#!/usr/bin/env python3
"""让急修、提速和修复类 PR 排到内容类前面。在本机运行，不占 CI。

用法：推送之后运行 python3 -B tools/ci_front.py PR号 [--dry-run]

CI 队列没有优先级设置，只能换先后：把排在这个 PR 前面、一个任务都还没开始的较低档运行
取消后立刻重新触发，它们就排到后面去了。没有扣住不放的状态，不运行本工具时一切照旧。
正在跑的、主干和打包的运行不动。取消后、重新触发前被掐断也不会丢：每次运行都先把打开的 PR
当前提交上停在“已取消”的检查补触发。同一台机器只允许一个实例挪队列。规则见 docs/guides/collaboration.md。
"""

import argparse
import json
import re
import subprocess
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

URGENT, SPEED, FIX, CONTENT = 0, 1, 2, 3
NAMES = {URGENT: "急修", SPEED: "提速", FIX: "修复", CONTENT: "内容"}
LABELS = {"ci:urgent": URGENT, "ci:speed": SPEED, "ci:fix": FIX, "ci:content": CONTENT}
FIX_TITLE = re.compile(r"^\s*((hot)?fix\b|revert\b|修|回退)", re.I)
# 等了这么久或被让过这么多次的运行不再往后挪，免得内容类一直跑不上。
MAX_AGE_MINUTES = 60
MAX_ATTEMPT = 2
# 标题不像修复、新增又超过这么多行，多半是内容里夹带了修复。只提醒，不拦。
MIXED_ADDITIONS = 300
# 取消要过一阵才生效，负载高时不止一分钟。
CANCEL_POLLS = 90
# 推送后检查要过一会儿才出现。
WAIT_RUNS_SECONDS = 90
ROOT = Path(__file__).resolve().parents[1]


def tier(title, labels):
    """标签优先（多个时取最急的）；没有标签看标题；判断不了算内容。急修和提速只认标签。"""
    marked = [LABELS[name] for name in labels if name in LABELS]
    if marked:
        return min(marked)
    return FIX if FIX_TITLE.search(title) else CONTENT


def looks_mixed(title, additions):
    return not FIX_TITLE.search(title) and additions > MIXED_ADDITIONS


def stamp(text):
    return datetime.fromisoformat(text.replace("Z", "+00:00"))


def waiting_since(jobs):
    """还在排队的任务里最早的入队时间；没有排队的返回 None。"""
    times = [stamp(j["created_at"]) for j in jobs if j["status"] == "queued"]
    return min(times, default=None)


def untouched(jobs):
    """一个任务都没开始。"""
    return bool(jobs) and all(j["status"] == "queued" for j in jobs)


def may_yield(run, mine, heads, now):
    """这个运行能不能往后挪。heads 是打开的 PR：当前提交 → 档位。"""
    other = heads.get(run["head_sha"])
    age = (now - stamp(run["created_at"])).total_seconds() / 60
    return (
        run["event"] == "pull_request"
        and other is not None  # 旧提交重跑会顶掉新提交的检查。
        and other > mine
        and age < MAX_AGE_MINUTES
        and run["run_attempt"] <= MAX_ATTEMPT
        and not retired(run)
    )


# 这些工作流已改到版本标签上跑。旧 PR 上被取消的运行不能再补触发或挪队重跑。
RETIRED = {"client-check", "industrial", "network", "showcase", "android-check", "android-package",
           "lab", "telemetry", "autoplay", "release", "save-perf"}


def retired(run):
    return run.get("path", "").split("@")[0].rsplit("/", 1)[-1].removesuffix(".yml") in RETIRED


def stranded(runs):
    """被取消后没人接上的运行：每个工作流最新的那次停在已取消。"""
    latest = {}
    for run in sorted(runs, key=lambda r: r["id"]):
        latest[run["workflow_id"]] = run
    return [r for r in latest.values()
            if r["status"] == "completed" and r["conclusion"] == "cancelled" and not retired(r)]


def gh(*args, check=True):
    done = subprocess.run(["gh", "api", *args], cwd=ROOT, capture_output=True, text=True)
    if done.returncode:
        if check:
            sys.exit(f"接口调用失败：{' '.join(args)}\n{done.stderr.strip()}")
        return None
    return json.loads(done.stdout) if done.stdout.strip() else {}


def repo_name():
    done = subprocess.run(["git", "remote", "get-url", "origin"], cwd=ROOT, capture_output=True, text=True, check=True)
    parts = done.stdout.strip().rstrip("/").removesuffix(".git").replace(":", "/").split("/")
    return "/".join(parts[-2:])


def pages(path, key=None):
    found = []
    for page in range(1, 11):
        data = gh(f"{path}{'&' if '?' in path else '?'}per_page=100&page={page}")
        items = data[key] if key else data
        found += items
        if len(items) < 100:
            break
    return found


def jobs_of(repo, run):
    return pages(f"repos/{repo}/actions/runs/{run['id']}/jobs", "jobs")


def own_queue_time(repo, head):
    """这个 PR 当前提交最早还在排队的时间。等检查出现，没有排队的返回 None。"""
    deadline = time.monotonic() + WAIT_RUNS_SECONDS
    while True:
        runs = pages(f"repos/{repo}/actions/runs?head_sha={head}", "workflow_runs")
        times = [t for r in runs if r["status"] != "completed" for t in [waiting_since(jobs_of(repo, r))] if t]
        if times:
            return min(times)
        if runs or time.monotonic() > deadline:
            return None
        time.sleep(10)


def rerun(repo, run):
    """重新触发。别人已经触发过也算成功。"""
    base = f"repos/{repo}/actions/runs/{run['id']}"
    if gh("-X", "POST", f"{base}/rerun", check=False) is not None:
        return True
    now = gh(base, check=False)
    return bool(now) and now["status"] != "completed"


def recover(repo, heads, dry_run):
    """补触发以前没接上的运行，返回个数。只看打开的 PR 的当前提交。"""
    count = 0
    for head in heads:
        runs = pages(f"repos/{repo}/actions/runs?head_sha={head}&event=pull_request", "workflow_runs")
        for run in stranded(runs):
            print(f"补触发：{run['name']} · {run['head_branch']} · {run['id']}", flush=True)
            if not dry_run and not rerun(repo, run):
                print(f"没能重新触发：{run['id']}", flush=True)
            count += 1
    return count


def take_lock():
    """拿不到说明本机另一个实例正在挪。返回值要一直留着。"""
    path = ROOT / "target" / "ci_front.lock"
    path.parent.mkdir(exist_ok=True)
    handle = path.open("w")
    try:
        import fcntl
        fcntl.flock(handle, fcntl.LOCK_EX)
    except ImportError:
        pass  # 没有文件锁的系统上，重复触发由 rerun 兜住。
    return handle


def requeue(repo, run):
    """取消后立刻重新触发。返回是否排回去了。"""
    base = f"repos/{repo}/actions/runs/{run['id']}"
    if gh("-X", "POST", f"{base}/cancel", check=False) is None:
        return True  # 取消不掉说明它没受影响。
    for _ in range(CANCEL_POLLS):
        time.sleep(2)
        now = gh(base, check=False)
        if now and now["status"] == "completed":
            break
    pull = gh(f"repos/{repo}/commits/{run['head_sha']}/pulls", check=False) or []
    if pull and all(p["state"] != "open" or p["head"]["sha"] != run["head_sha"] for p in pull):
        return True  # 期间推了新提交，新提交自己有检查。
    for _ in range(3):
        if rerun(repo, run):
            return True
        time.sleep(5)
    print(f"没能重新触发，手动执行：gh api -X POST {base}/rerun", flush=True)
    return False


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("number", type=int, nargs="?", default=0, help="急修、提速或修复类 PR 号；不给就只做补触发")
    parser.add_argument("--dry-run", action="store_true", help="只列出会挪动的运行")
    args = parser.parse_args()
    repo = repo_name()
    with take_lock():
        return front(repo, args)


def front(repo, args):

    opened = pages(f"repos/{repo}/pulls?state=open")
    heads = {p["head"]["sha"]: tier(p["title"], [x["name"] for x in p["labels"]]) for p in opened}
    recover(repo, heads, args.dry_run)
    target = next((p for p in opened if p["number"] == args.number), None)
    if not args.number:
        return 0
    if target is None:
        print("PR 不在打开状态")
        return 2
    mine = heads[target["head"]["sha"]]
    print(f"#{args.number} 按{NAMES[mine]}处理", flush=True)
    if mine == CONTENT:
        print("内容类照常排队。它若是修复，加标签 ci:fix 或 ci:urgent 再运行。")
        return 0
    additions = gh(f"repos/{repo}/pulls/{args.number}")["additions"]
    if mine != SPEED and looks_mixed(target["title"], additions):
        print(f"提醒：标题不像修复，且新增 {additions} 行。以内容为主的 PR 不该挂 ci:fix，把修复拆出来单独提。")
    since = own_queue_time(repo, target["head"]["sha"])
    if since is None:
        print("它没有在排队的任务，不用挪。")
        return 0

    now = datetime.now(timezone.utc)
    queued = pages(f"repos/{repo}/actions/runs?status=queued", "workflow_runs")
    ahead = []
    for run in queued:
        if may_yield(run, mine, heads, now):
            jobs = jobs_of(repo, run)
            if untouched(jobs) and waiting_since(jobs) <= since:
                ahead.append(run)
    failed = 0
    for run in ahead:
        print(f"让位：{run['name']} · {run['head_branch']} · {run['id']}", flush=True)
        if not args.dry_run:
            failed += not requeue(repo, run)
    print(f"{'会' if args.dry_run else '已'}挪动 {len(ahead)} 个运行")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
