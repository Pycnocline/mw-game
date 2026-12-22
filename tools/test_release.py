"""离线走查 tools/nightly/release.sh：用本地状态替身代替 gh，不访问网络。"""

import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "nightly" / "release.sh"
ASSETS = [
    "mw-nightly-windows-x64.zip",
    "mw-nightly-linux-x64.tar.gz",
    "mw-nightly-macos-arm64.zip",
    "mw-server-windows-x64.zip",
    "mw-server-linux-x64.tar.gz",
    "mw-server-macos-arm64.zip",
    "mw-wiki.zip",
]
# 状态：releases 按标签记录；faults 按“操作:标签”记录剩余故障次数。
FAKE = '''
import json, os, sys
path = os.environ["FAKE_STATE"]
state = json.load(open(path))
args = sys.argv[1:]
def save():
    json.dump(state, open(path, "w"))
def option(name, default=None):
    return args[args.index(name) + 1] if name in args else default
def fault(key):
    left = state["faults"].get(key, 0)
    if left:
        state["faults"][key] = left - 1
        save()
    return bool(left)
rel = state["releases"]
if args[0] == "api":
    path = args[1]
    if "/actions/runs/" in path:
        number = path.rsplit("/", 1)[1]
        print("in_progress" if number in state["running"] else "completed")
    elif "/compare/" in path:
        base, head = path.rsplit("/", 1)[1].split("...")
        print("ahead" if [base, head] in state["newer"] else "diverged")
    sys.exit(0)
op = args[1]
if op == "list":
    for tag, item in rel.items():
        print("true" if item["draft"] else "false", tag)
    sys.exit(0)
tag = args[2]
if fault(op + ":" + tag):
    sys.exit(1)
if op == "create":
    rel[tag] = {"draft": True, "sha": option("--target"), "assets": []}
elif tag not in rel:
    sys.exit(1)
elif op == "view":
    if option("--json") == "assets":
        print("\\n".join(rel[tag]["assets"]))
    else:
        print(rel[tag]["sha"])
elif op == "upload":
    rel[tag]["assets"].append(os.path.basename(args[3]))
elif op == "delete":
    del rel[tag]
elif op == "edit":
    lost = fault("timeout:" + tag)
    new = option("--tag", tag)
    if new != tag and new in rel:
        sys.exit(1)
    item = rel.pop(tag)
    if "--draft=false" in args:
        item["draft"] = False
    item["sha"] = option("--target", item["sha"])
    rel[new] = item
    save()
    sys.exit(1 if lost else 0)
save()
'''


def release(sha, draft=False, assets=ASSETS):
    return {"draft": draft, "sha": sha, "assets": list(assets)}


@unittest.skipUnless(os.name == "posix", "需要 bash")
class ReleaseScript(unittest.TestCase):
    def run_script(self, mode, releases, faults=None, staging="nightly-staging-2",
                   running=(), newer=()):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            gh = root / "gh"
            gh.write_text(f"#!{sys.executable}\n{FAKE}", encoding="utf-8")
            gh.chmod(0o755)
            state = root / "state.json"
            state.write_text(json.dumps({"releases": releases, "faults": faults or {},
                                         "running": list(running), "newer": list(newer)}))
            (root / "notes.md").write_text("说明")
            env = dict(os.environ, PATH=f"{root}{os.pathsep}{os.environ['PATH']}",
                       FAKE_STATE=str(state), RELEASE_WAIT="0")
            done = subprocess.run(["bash", str(SCRIPT), mode, staging, "new"],
                                  cwd=root, env=env, capture_output=True, text=True)
            return done.returncode, json.loads(state.read_text())["releases"]

    def ready(self):
        return {"nightly": release("old"), "nightly-staging-2": release("new", True)}

    def test_first_release(self):
        code, after = self.run_script("publish", {"nightly-staging-2": release("new", True)})
        self.assertEqual(code, 0)
        self.assertEqual(after, {"nightly": release("new")})

    def test_replaces_and_cleans(self):
        before = self.ready()
        before["nightly-staging-1"] = release("lost", True)
        code, after = self.run_script("publish", before)
        self.assertEqual(code, 0)
        self.assertEqual(after, {"nightly": release("new")})

    def test_retry_succeeds(self):
        code, after = self.run_script("publish", self.ready(), {"edit:nightly-staging-2": 2})
        self.assertEqual(code, 0)
        self.assertEqual(after, {"nightly": release("new")})

    def test_timeout_after_success(self):
        code, after = self.run_script("publish", self.ready(), {"timeout:nightly-staging-2": 1})
        self.assertEqual(code, 0)
        self.assertEqual(after, {"nightly": release("new")})

    def test_persistent_failure_restores_old(self):
        code, after = self.run_script("publish", self.ready(), {"edit:nightly-staging-2": 9})
        self.assertEqual(code, 1)
        self.assertEqual(after, self.ready())

    def test_restore_failure_keeps_old_public(self):
        faults = {"edit:nightly-staging-2": 9, "edit:nightly-previous": 9}
        code, after = self.run_script("publish", self.ready(), faults)
        self.assertEqual(code, 1)
        self.assertEqual(after["nightly-previous"], release("old"))
        self.assertIn("nightly-staging-2", after)

    def test_rename_failure_changes_nothing(self):
        code, after = self.run_script("publish", self.ready(), {"edit:nightly": 9})
        self.assertEqual(code, 1)
        self.assertEqual(after, self.ready())

    def test_incomplete_draft_keeps_old(self):
        before = self.ready()
        before["nightly-staging-2"]["assets"].remove("mw-wiki.zip")
        code, after = self.run_script("publish", before)
        self.assertEqual(code, 1)
        self.assertEqual(after, before)

    def test_stage_keeps_complete_draft(self):
        before = {"nightly-staging-0": release("half", True, ASSETS[:1]),
                  "nightly-staging-1": release("full", True)}
        code, after = self.run_script("stage", before)
        self.assertEqual(code, 0)
        self.assertEqual(sorted(after), ["nightly-staging-1", "nightly-staging-2"])
        self.assertEqual(after["nightly-staging-2"]["assets"], ["THIRD_PARTY_LICENSES.txt"])

    def test_stage_keeps_draft_when_query_fails(self):
        before = {"nightly-staging-1": release("full", True)}
        code, after = self.run_script("stage", before, {"view:nightly-staging-1": 9})
        self.assertEqual(code, 0)
        self.assertIn("nightly-staging-1", after)

    def test_stage_leaves_running_draft(self):
        before = {"nightly-staging-1": release("half", True, ASSETS[:1])}
        code, after = self.run_script("stage", before, running=["1"])
        self.assertEqual(code, 0)
        self.assertIn("nightly-staging-1", after)

    def test_publish_leaves_running_draft(self):
        before = self.ready()
        before["nightly-staging-3"] = release("next", True, ASSETS[:1])
        code, after = self.run_script("publish", before, running=["3"])
        self.assertEqual(code, 0)
        self.assertEqual(sorted(after), ["nightly", "nightly-staging-3"])

    def test_older_run_never_replaces_newer(self):
        before = self.ready()
        before["nightly"] = release("newest")
        code, after = self.run_script("publish", before, newer=[["new", "newest"]])
        self.assertEqual(code, 0)
        self.assertEqual(after, {"nightly": release("newest")})


if __name__ == "__main__":
    unittest.main()
