"""判退化之前核对指令数，排除代码摆放位置造成的假象。

同样的指令换一个二进制，热循环对齐不同就能稳定快慢两三成，多测几批去不掉。指令数不受
摆放位置和机器状态影响，所以耗时判为退化时，用 valgrind 再数一次两侧执行的指令。指令没有变多
就降为“变慢？”：仍写进报告并告警，因为缓存未命中、锁等待这类真实变慢也不增加指令。

只数 `scale_curve/tick.rs` 里 counted_build 与 counted_step 两个函数，采样刻一刻不少，预热和
取摘要不算在内：休眠的对象常在取摘要时补账，算进去会把省下的工作又加回来。
"""

import re
import shutil
import subprocess
import tempfile
import time
from pathlib import Path

# 指令数增加不超过这个比例，算没有变多。
SAME = 1.02
# 单侧单次计数的时限与整次运行的总预算（秒）。超过就维持原判，不能让核对拖垮夜间运行。
LIMIT, BUDGET = 900, 2700
# valgrind 下大约慢多少倍，用来事先跳过注定超时的档位。
SLOWDOWN = 60


def instructions(argv):
    """运行一次，返回建场景与全部采样刻各自的指令数（含被调函数）。"""
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp) / "callgrind.out"
        cmd = ["valgrind", "--tool=callgrind", f"--callgrind-out-file={out}", *map(str, argv), "--out", "/dev/null"]
        subprocess.run(cmd, check=True, capture_output=True, timeout=LIMIT)
        table = subprocess.run(["callgrind_annotate", "--inclusive=yes", "--threshold=100", str(out)],
                               check=True, capture_output=True, text=True, timeout=LIMIT).stdout
    return {part: total(table, f"counted_{part}") for part in ("build", "step")}


def total(table, name):
    """从 callgrind_annotate 的表里取函数 name 的指令数。"""
    found = [int(m[1].replace(",", "")) for m in re.finditer(rf"^\s*([\d,]+) \([^)]*\)\s.*\b{name}\b", table, re.M)]
    if not found:
        raise ValueError(f"没有数到 {name}")
    return max(found)


class Recheck:
    """核对一次对比里的全部退化项，共用一份时间预算。"""

    def __init__(self, count=instructions):
        self.count, self.left = count, BUDGET
        self.ready = count is not instructions or bool(shutil.which("valgrind") and shutil.which("callgrind_annotate"))

    def ratios(self, sides, row, flags):
        old, new = (self.count(s.command(row["name"], flags)) for s in sides)
        return {part: new[part] / max(old[part], 1) for part in ("build", "step")}

    def expected(self, row, ticks):
        """两侧各数一次大约要多少秒。"""
        found = row["metrics"]
        return sum(found["setup"][s] + ticks * found["mean"][s] for s in ("base", "head")) / 1e9 * SLOWDOWN

    def __call__(self, rows, sides):
        """就地改判并写备注。分配类指标是确定量，不受影响。"""
        for row in rows:
            slow = [k for k in ("mean", "p50", "p99", "setup") if row["metrics"].get(k, {}).get("verdict") == "slower"]
            if slow:
                row["note"] += " " + self.check(row, slow, sides)

    def check(self, row, slow, sides):
        if not self.ready:
            return "没有 valgrind，未核对指令数"
        flags = ["--full", "--min-n", str(row["n"]), "--max-n", str(row["n"]), "--time-only"]
        ticks = row["warmup"] + row["ticks"]
        if slow == ["setup"]:
            flags, ticks = [*flags, "--warmup", "0", "--ticks", "1"], 1
        cost = self.expected(row, ticks)
        if cost > min(self.left, 2 * LIMIT):
            return "规模太大，未核对指令数"
        print(f"  {row['name']} n={row['n']}: 核对指令数，约 {cost:.0f} 秒", flush=True)
        start = time.monotonic()
        try:
            found = self.ratios(sides, row, flags)
        except (subprocess.SubprocessError, ValueError) as error:
            return f"指令数没有数成（{type(error).__name__}），维持原判"
        finally:
            self.left -= time.monotonic() - start
        row["instructions"] = found
        for name in slow:
            # 总指令数看不出个别刻的尖峰：只有 P99 变慢时不改判。
            hidden = name == "p99" and row["metrics"]["mean"]["verdict"] == row["metrics"]["p50"]["verdict"] == "same"
            if found["build" if name == "setup" else "step"] <= SAME and not hidden:
                row["metrics"][name]["verdict"] = "maybe-slower"
        parts = [f"建场景 ×{found['build']:.3f}"] + ([f"采样刻 ×{found['step']:.3f}"] if slow != ["setup"] else [])
        return "指令数：" + "，".join(parts)
