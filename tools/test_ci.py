"""用隔离的命令替身验证工具链选择、只清工作区包和错误传播。"""

import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

SCRIPTS = Path(__file__).resolve().parent / "ci"


class QuickCheck(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        shutil.copytree(SCRIPTS, self.root / "tools/ci")
        for name in ("bin", "network", "client"):
            (self.root / name).mkdir()
        self.log = self.root / "calls"
        self.env = dict(os.environ, PATH=f"{self.root}/bin:{os.environ['PATH']}", LOG=str(self.log))
        self.env.pop("RUSTFLAGS", None)
        self.stub("cargo", 'echo "$PWD $*" >> "$LOG"')
        self.stub("rustup", 'echo "$*" >> "$LOG"')
        self.stub("rustc", 'echo "$PWD/fake"')
        self.stub("uname", 'if [ "$1" = -s ]; then echo Linux; else echo x86_64; fi')
        (self.root / "client/rust-toolchain.toml").write_text(
            '[toolchain]\nchannel="1.99.0"\ntargets=["unused"]\n'
        )

    def stub(self, name, body):
        path = self.root / "bin" / name
        path.write_text("#!/bin/sh\n" + body + "\n")
        path.chmod(0o755)

    def execute(self, script, *args, ok=True):
        result = subprocess.run(
            ["bash", f"tools/ci/{script}.sh", *args], cwd=self.root, env=self.env,
            capture_output=True, text=True,
        )
        self.assertEqual(result.returncode == 0, ok, result.stderr)
        return result.stdout

    def test_client_minimal_without_linker(self):
        self.assertEqual(self.execute("rust", "client"), "RUSTUP_TOOLCHAIN=1.99.0\n")
        self.assertEqual(self.log.read_text().splitlines(),
                         ["toolchain install 1.99.0 --profile minimal --no-self-update"])

    def test_preserve_flags_and_components_with_linker(self):
        linker = self.root / "fake/lib/rustlib/x86_64-unknown-linux-gnu/bin/gcc-ld/ld.lld"
        linker.parent.mkdir(parents=True)
        linker.touch(mode=0o755)
        self.env["RUSTFLAGS"] = "-C opt-level=1"
        for project in ("root", "network"):
            env = self.execute("rust", project, "rustfmt", "clippy")
            self.assertIn("RUSTUP_TOOLCHAIN=1.92.0\n", env)
            self.assertIn(f"PATH={linker.parent}:", env)
            self.assertIn("RUSTFLAGS=-C opt-level=1 -C link-arg=-fuse-ld=lld\n", env)
        self.assertIn("--component rustfmt --component clippy", self.log.read_text())

    def test_only_clean_local_packages_in_requested_workspace(self):
        workspace = self.root / "network"
        (workspace / "target").mkdir()
        (workspace / "Cargo.lock").write_text(
            '[[package]]\nname="local"\nversion="1.0"\n'
            '[[package]]\nname="path-dep"\nversion="1.0"\n'
            '[[package]]\nname="external"\nversion="1.0"\nsource="registry"\n'
        )
        self.execute("deps", "network")
        self.assertEqual(self.log.read_text().strip(),
                         f"{workspace} clean --locked --offline --package=local --package=path-dep")
        self.execute("deps", "network", "release")
        self.assertEqual(self.log.read_text().splitlines()[-1],
                         f"{workspace} clean --locked --offline --release --package=local --package=path-dep")
        self.stub("cargo", "exit 7")
        self.execute("deps", "network", ok=False)

    def test_reject_unknown_workspace_and_empty_package_set(self):
        self.execute("rust", "unknown", ok=False)
        self.execute("deps", "..", ok=False)
        self.execute("deps", "root", "unknown", ok=False)
        (self.root / "Cargo.lock").write_text("package = []\n")
        self.execute("deps", "root", ok=False)
        self.assertFalse(self.log.exists())

    def test_read_only_cache_and_main_writer(self):
        self.env.update(HOME=str(self.root))
        self.env.pop("RUSTC_WRAPPER", None)
        self.stub("sudo", "exit 9")
        self.stub("cargo", 'echo "${RUSTC_WRAPPER:-off} $*" >> "$LOG"')
        self.stub("sccache", 'echo "$SCCACHE_DIR $SCCACHE_CACHE_SIZE $*" >> "$LOG"')
        self.execute("play", "read", "build", "--locked")
        self.assertEqual(self.log.read_text().splitlines(), ["off build --locked"])
        self.execute("play", "write", "test", "--locked")
        cache = self.root / ".cache/sccache"
        stats = f"{cache} 750M --show-stats"
        # 玩法测试走并行运行器：先只编译，跑完测试程序后跑文档测试。
        self.assertEqual(self.log.read_text().splitlines()[-3:], [
            "sccache test --no-run --message-format=json-render-diagnostics --locked",
            "sccache test --doc --locked",
            stats,
        ])
        cache.mkdir(parents=True)
        self.execute("play", "read", "build", "--locked")
        self.assertEqual(self.log.read_text().splitlines()[-2:], ["sccache build --locked", stats])
        self.stub("cargo", "exit 7")
        self.execute("play", "read", "build", ok=False)
        self.execute("play", "unknown", ok=False)
