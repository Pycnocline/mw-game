"""性能基准的执行层：构建示例、绑核、启动、收集逐刻原始样本、准备对照版本。

新增一组场景：写一个示例，支持 --list、--only、--warmup、--ticks、--time-only、--full、--min-n、--max-n、
--out，用 `scale_curve/tick.rs` 输出 mw-game/scale-samples/v1，再在 SUITES 登记一行。
"""

import json
import os
import platform
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FORMAT = "mw-game/scale-samples/v1"
# 工作区目录、包名、示例名、示例所在目录。
SUITES = [
    (".", "mw-headless", "scale_curve", "apps/mw-headless/examples"),
    ("network", "mw-network", "publish_curve", "network/examples"),
    (".", "mw-headless", "mixed_curve", "apps/mw-headless/examples"),
    (".", "mw-headless", "site_curve", "apps/mw-headless/examples"),
]
# 各示例共用的场景源码子目录。对照版本默认换成当前版本的示例与这些目录。
SCENES = ("scale_curve", "mixed_site")


def run(cmd, **kwargs):
    print("+", " ".join(map(str, cmd)), flush=True)
    return subprocess.run(cmd, check=True, **kwargs)


def pick_cpus(want):
    """返回要绑的核列表文本；空串表示不绑，第二项为不绑的原因。"""
    if want == "off":
        return "", "按参数关闭"
    if not hasattr(os, "sched_getaffinity") or not shutil.which("taskset"):
        return "", f"{platform.system()} 上没有 taskset，已降级为不绑核"
    # auto 取可用核里编号最大的一个，避开通常处理中断的低编号核。
    return (str(max(os.sched_getaffinity(0))) if want == "auto" else want), ""


def cpu_set(text):
    """把 0-2,5 这样的核列表展开成集合。"""
    out = set()
    for part in text.split(","):
        first, _, last = part.partition("-")
        out |= set(range(int(first), int(last or first) + 1))
    return out


class Side:
    """一个待测版本：源码树加构建好的示例。给了 only 时，凑齐这些场景就不再构建其余工作区。"""

    def __init__(self, label, tree, suites=SUITES, only=None, optional=False):
        """optional：某组场景在这个版本上构建不了就记进 broken 并跳过，不中断其余各组。"""
        self.label, self.tree, self.cases, self.broken = label, Path(tree), {}, []
        for workspace, package, example, _ in suites:
            if only and set(only) <= self.cases.keys():
                break
            # 每侧各用自己的构建目录。共用时，cargo 按修改时间判断新旧，会把另一侧的产物
            # 当成最新的直接复用，于是拿同一个二进制自己比自己。
            target = (self.tree / workspace / "target").resolve()
            cmd = ["cargo", "build", "--release", "--locked", "-p", package, "--example", example]
            try:
                run([*cmd, "--target-dir", str(target)], cwd=self.tree / workspace)
            except subprocess.CalledProcessError:
                if not optional:
                    raise
                self.broken.append(example)
                continue
            built = target / "release" / "examples" / (example + (".exe" if os.name == "nt" else ""))
            listed = subprocess.run([built, "--list"], check=True, capture_output=True, text=True, encoding="utf-8")
            for line in listed.stdout.splitlines():
                self.cases[line.split()[0]] = built

    def same_binary(self, other, case):
        """两侧二进制逐字节相同：没有可比的差别，或构建有误。"""
        return self.cases[case].read_bytes() == other.cases[case].read_bytes()

    def command(self, case, flags):
        """只跑该场景的命令行。"""
        return [self.cases[case], "--only", case, *flags]

    def launch(self, case, flags, cpus):
        """启动一次，返回该场景的报告对象。"""
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "samples.json"
            pin = ["taskset", "-c", cpus] if cpus else []
            subprocess.run([*pin, *self.command(case, flags), "--out", out], check=True)
            doc = json.loads(out.read_text(encoding="utf-8"))
        if doc["format"] != FORMAT:
            raise ValueError(f"不是 {FORMAT} 报告")
        if cpus and cpu_set(doc["cpus"]) != cpu_set(cpus):
            raise RuntimeError(f"绑核未生效：要求 {cpus}，实际 {doc['cpus']}")
        return doc


class Series:
    """一侧某个场景的多轮样本，按档位归集。"""

    def __init__(self):
        self.meta, self.tiers = {}, {}

    def add(self, doc):
        case = doc["cases"][0]
        self.meta = {k: case[k] for k in ("name", "unit", "cap_note")}
        self.meta |= {k: doc[k] for k in ("seed", "tick_ms")}
        for tier in case["tiers"]:
            kept = self.tiers.setdefault(tier["n"], {"rounds": [], "setups": []})
            for key in ("digest", "warmup", "ticks"):
                if kept.setdefault(key, tier[key]) != tier[key]:
                    raise RuntimeError(f"{case['name']} n={tier['n']} 各轮的 {key} 不同，场景不确定")
            kept["rounds"].append(tier["samples_ns"])
            kept["setups"].append(tier["setup_ns"])
            for key, name in (("allocs_per_step", "allocs"), ("bytes_per_step", "bytes"), ("live_bytes", "live_bytes")):
                if key in tier:
                    kept[name] = tier[key]

    def extend(self, other):
        """并入同一场景另一批的样本。"""
        for n, more in other.tiers.items():
            if more["digest"] != self.tiers[n]["digest"]:
                raise RuntimeError(f"{self.meta['name']} n={n} 两批末状态摘要不同，场景不确定")
            self.tiers[n]["rounds"] += more["rounds"]
            self.tiers[n]["setups"] += more["setups"]


def collect(sides, case, rounds, flags, cpus):
    """交替启动各侧（ABBA 次序，避免某一侧总在前面），返回与 sides 同序的 Series。"""
    series = [Series() for _ in sides]
    for index in range(rounds):
        order = list(zip(sides, series, strict=True))
        for side, kept in order if index % 2 == 0 else reversed(order):
            extra = flags if index == 0 else [*flags, "--time-only"]
            kept.add(side.launch(case, extra, cpus))
    return series


def git(*args, cwd=ROOT):
    return subprocess.run(["git", *args], cwd=cwd, check=True, capture_output=True, text=True).stdout.strip()


def checkout(ref, where, overlay=True, suites=SUITES):
    """在独立工作树里检出 ref。overlay 时换上当前版本的场景源码，两侧只差生产代码。"""
    try:
        commit = git("rev-parse", "--verify", f"{ref}^{{commit}}")
    except subprocess.CalledProcessError:
        # 只有浅克隆才浅抓取；对完整克隆用 --depth 会把它变成浅克隆。
        shallow = ["--depth=1"] if git("rev-parse", "--is-shallow-repository") == "true" else []
        run(["git", "fetch", *shallow, "origin", ref], cwd=ROOT)
        commit = git("rev-parse", "FETCH_HEAD")
    run(["git", "worktree", "add", "--detach", "--force", str(where), commit], cwd=ROOT)
    for *_, example, source in suites if overlay else []:
        (where / source).mkdir(parents=True, exist_ok=True)
        shutil.copy2(ROOT / source / f"{example}.rs", where / source / f"{example}.rs")
        for scene in SCENES:
            if (ROOT / source / scene).is_dir():
                shutil.rmtree(where / source / scene, ignore_errors=True)
                shutil.copytree(ROOT / source / scene, where / source / scene)
    return commit


def drop_checkout(where):
    subprocess.run(["git", "worktree", "remove", "--force", str(where)], cwd=ROOT, check=False)


def machine(cpus, reason):
    """测量环境，写进报告。"""
    model = platform.processor()
    info = Path("/proc/cpuinfo")
    if info.exists():
        lines = info.read_text(encoding="utf-8").splitlines()
        model = next((x.split(":", 1)[1].strip() for x in lines if x.startswith("model name")), model)
    rustc = subprocess.run(["rustc", "--version"], capture_output=True, text=True, check=True).stdout.strip()
    return {
        "os": platform.system(), "arch": platform.machine(), "cpu": model, "logical_cpus": os.cpu_count(),
        "rustc": rustc, "pinned": cpus or None, "unpinned_reason": reason or None, "python": sys.version.split()[0],
    }
