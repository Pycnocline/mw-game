"""tools/ci/parallel_test.py 从编译消息里挑测试程序、汇总失败。"""

import json
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "ci"))
import parallel_test  # noqa: E402


def artifact(name, test, executable="/bin/true"):
    return json.dumps({"reason": "compiler-artifact", "executable": executable, "profile": {"test": test},
                       "manifest_path": "/w/crates/甲/Cargo.toml", "target": {"name": name}})


class ParallelTest(unittest.TestCase):
    def test_only_test_executables(self):
        lines = [artifact("unit", True), artifact("app", False), artifact("lib", True, None), "warning: 甲"]
        self.assertEqual(parallel_test.test_binaries(lines), [("甲::unit", "/bin/true", Path("/w/crates/甲"))])

    @unittest.skipUnless(Path("/bin/false").exists(), "需要 /bin/false")
    def test_failures_are_collected(self):
        binaries = [("好", "/bin/true", Path("/")), ("坏", "/bin/false", Path("/"))]
        self.assertEqual([name for name, _ in parallel_test.run_all(binaries, 2)], ["坏"])


if __name__ == "__main__":
    unittest.main()
