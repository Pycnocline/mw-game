#!/usr/bin/env python3
"""几个测试程序同时跑的 cargo test。

用法：python3 -B tools/ci/parallel_test.py [--jobs N] [--alone 名字]... -- <cargo test 的参数>
--alone 指定按耗时判过的测试程序：等其他程序跑完后单独运行。

cargo test 编译完后一个接一个地运行测试程序，很多时间里只有一个核在干活。这里先只编译，
再同时运行几个。工作目录和 CARGO_MANIFEST_DIR 与 cargo 一致，文档测试最后照常跑。
任何一个失败则整体失败，失败的输出放在最后。
"""

import argparse
import json
import os
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor, as_completed
from pathlib import Path


def test_binaries(messages):
    """从编译消息里取出测试程序：[(名字, 可执行文件, 包目录)]。"""
    found = []
    for line in messages:
        item = json.loads(line) if line.startswith("{") else {}
        if item.get("reason") != "compiler-artifact" or not item.get("executable"):
            continue
        if item["profile"]["test"]:
            folder = Path(item["manifest_path"]).parent
            found.append((f"{folder.name}::{item['target']['name']}", item["executable"], folder))
    return found


def execute(binary):
    name, executable, folder = binary
    start = time.monotonic()
    done = subprocess.run(
        [executable], cwd=folder, env=os.environ | {"CARGO_MANIFEST_DIR": str(folder)},
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace",
    )
    return name, done.returncode, time.monotonic() - start, done.stdout


def run_all(binaries, jobs, alone=()):
    """同时运行，边完成边打印，alone 里的最后逐个单独运行；返回失败的 [(名字, 输出)]。"""
    failed = []

    def report(result):
        name, code, seconds, output = result
        print(f"::group::{'通过' if code == 0 else '失败'} {name} {seconds:.1f}s\n{output}::endgroup::", flush=True)
        if code:
            failed.append((name, output))

    last = [b for b in binaries if b[0].split("::")[-1] in alone]
    with ThreadPoolExecutor(jobs) as pool:
        for future in as_completed([pool.submit(execute, b) for b in binaries if b not in last]):
            report(future.result())
    for binary in last:
        report(execute(binary))
    return failed


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--jobs", type=int, default=3, help="同时运行的测试程序数")
    parser.add_argument("--alone", action="append", default=[], help="单独运行的测试程序名")
    parser.add_argument("cargo", nargs=argparse.REMAINDER, help="-- 之后的参数传给 cargo test")
    args = parser.parse_args(argv)
    extra = [a for a in args.cargo if a != "--"]

    build = subprocess.run(
        ["cargo", "test", "--no-run", "--message-format=json-render-diagnostics", *extra],
        stdout=subprocess.PIPE, text=True,
    )
    if build.returncode:
        return build.returncode
    binaries = test_binaries(build.stdout.splitlines())
    start = time.monotonic()
    failed = run_all(binaries, args.jobs, args.alone)
    print(f"{len(binaries)} 个测试程序用时 {time.monotonic() - start:.0f}s", flush=True)
    for name, output in failed:
        print(f"\n===== 失败：{name} =====\n{output[-6000:]}")
    if failed:
        return 1
    return subprocess.run(["cargo", "test", "--doc", *extra]).returncode


if __name__ == "__main__":
    sys.exit(main())
