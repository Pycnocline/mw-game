"""离线验收发版入口，工具替身只写临时目录。"""

import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile
import unittest


RELEASE = Path(__file__).parent / "release"
CARGO = r"""
set -eu
echo "${PWD##*/} ${RUSTFLAGS:-none} $*" >> "$CALLS"
[[ "$1" == build ]] || exit 0
case "${PWD##*/}" in
    client)
        name=mw-game; dst=target
        [[ "$*" != *mw-inspector* ]] || name=mw-inspector
        [[ "$*" != *mw-agent* ]] || name=mw-agent
        ;;
    network) name=mw-network; dst=target ;;
    *) name=mw-mcp; dst=network/target ;;
esac
if [[ "$RUNNER_OS" == Windows ]]; then name+=.exe; fi
mkdir -p "$dst/release"
cp "$FAKE" "$dst/release/$name"
"""
BIN = r"""
set -eu
[[ "$1" == --smoke ]]
mkdir -p "$MW_SAVE_DIR/logs"
echo OK > "$MW_SAVE_DIR/logs/game.log"
if [[ "${CRASH:-}" ]]; then
    mkdir -p "$MW_SAVE_DIR/crashes"
    touch "$MW_SAVE_DIR/crashes/file"
fi
"""


@unittest.skipUnless(os.name == "posix", "需要 bash")
class NativeRelease(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = root = Path(temp.name)
        (root / "tools/release").mkdir(parents=True)
        for script in ["native.sh", "assemble.sh", "prune_deps.sh", "package.sh", "server_package.sh", "开服说明.txt"]:
            shutil.copy(RELEASE / script, root / "tools/release")
        for directory in ["client", "network", "bin"]:
            (root / directory).mkdir()
        self.script("tools/verify_server.sh", 'test -x "$1"')
        self.script("bin/program", BIN)
        self.script("bin/cargo", CARGO)
        self.env = dict(os.environ, PATH=f"{root}/bin:{os.environ['PATH']}",
                        FAKE=str(root / "bin/program"), RUNNER_OS="Linux",
                        CALLS=str(root / "commands"), MW_OUTPUT=str(root / "env"),
                        PGO_CLIENT="client.data", PGO_SERVER="server.data")
        self.env.pop("RUSTFLAGS", None)

    def script(self, filename, body):
        file = self.root / filename
        file.write_text("#!/usr/bin/env bash\n" + body + "\n")
        file.chmod(0o755)

    def execute(self, script, *args, expect=0):
        result = subprocess.run(["bash", f"tools/release/{script}.sh", *args],
                                cwd=self.root, env=self.env, capture_output=True, text=True)
        self.assertEqual(result.returncode, expect, result.stderr)

    def test_isolation_and_linux_archive(self):
        for step in ["test", "client", "inspector", "agent", "server", "mcp"]:
            self.execute("native", step)
        calls = (self.root / "commands").read_text()
        self.assertIn("fmt --all -- --check", calls)
        self.assertIn("clippy --workspace --all-targets --locked -- -D warnings", calls)
        self.assertIn("test --workspace --locked --release", calls)
        self.assertIn("client -Cprofile-use=client.data build --release --locked", calls)
        self.assertIn("network -Cprofile-use=server.data build --release --locked", calls)
        self.assertIn("none build --release --locked -p mw-mcp --target-dir network/target", calls)
        self.env.update(x.split("=", 1) for x in (self.root / "env").read_text().splitlines())
        for f in ["assets/fonts/font", "assets/packs/default/index", "assets/packs/modern/pack.json",
                  "docs/guides/devtools.md", "README.txt", "THIRD_PARTY_LICENSES.txt"]:
            (self.root / f).parent.mkdir(parents=True, exist_ok=True)
            (self.root / f).write_text("fixture")
        self.execute("package", "bundle", "README.txt", "build test")
        with tarfile.open(self.root / "bundle.tar.gz") as archive:
            for name in ["mw-game", "mw-network", "mw-mcp", "mw-inspector", "mw-agent"]:
                self.assertTrue(archive.getmember(f"bundle/{name}").mode & 0o111)
            self.assertEqual(archive.extractfile("bundle/BUILD.txt").read(), b"build test\n")
            for name in ["assets/fonts/font", "assets/packs/default/index", "assets/packs/modern/pack.json",
                         "README.txt", "开发者工具说明.md", "第三方许可证.txt"]:
                self.assertIn(f"bundle/{name}", archive.getnames())
        with tarfile.open(self.root / "mw-server-bundle.tar.gz") as archive:
            self.assertTrue(archive.getmember("mw-server-bundle/mw-server").mode & 0o111)
            for name in ["开服说明.txt", "第三方许可证.txt", "BUILD.txt"]:
                self.assertIn(f"mw-server-bundle/{name}", archive.getnames())

    def test_recording_ships_only_with_rolling_builds(self):
        self.env["PGO_CLIENT"] = ""
        self.execute("native", "client")
        self.env["MW_TRACE"] = "1"
        self.execute("native", "client")
        formal, rolling = (self.root / "commands").read_text().splitlines()
        self.assertTrue(rolling.endswith("-p mw-desktop --features trace"))
        self.assertTrue(formal.endswith("-p mw-desktop"))

    def test_crash_aborts_before_exporting_executable(self):
        self.env["CRASH"] = "1"
        self.execute("native", "client", expect=1)
        self.assertFalse((self.root / "env").exists())

    def test_macos_single_arch_archive(self):
        self.env["RUNNER_OS"] = "macOS"
        for step in ["client", "server", "mcp"]:
            self.execute("native", step)
        self.assertNotIn("--target ", (self.root / "commands").read_text().splitlines()[0])
        self.env.update(x.split("=", 1) for x in (self.root / "env").read_text().splitlines())
        self.script("bin/ditto", 'test -x "$4/mw-mcp" || test -x "$4/mw-server"')
        for f in ["assets/fonts/font", "assets/packs/default/index", "assets/packs/modern/pack.json",
                  "docs/guides/devtools.md", "README.txt", "THIRD_PARTY_LICENSES.txt"]:
            (self.root / f).parent.mkdir(parents=True, exist_ok=True)
            (self.root / f).write_text("fixture")
        self.execute("package", "bundle", "README.txt", "build test")

    def test_assemble_requires_each_binary_once(self):
        for job, names in [("client", ["mw-game"]), ("server", ["mw-network", "mw-mcp"]),
                           ("inspector", ["mw-inspector"])]:
            (self.root / "parts" / job).mkdir(parents=True)
            for name in names:
                (self.root / "parts" / job / name).write_text("x")
        self.execute("assemble", "parts")
        self.assertEqual((self.root / "env").read_text().splitlines(), [
            "EXE=parts/client/mw-game", "SRV=parts/server/mw-network",
            "MCP=parts/server/mw-mcp", "INSPECTOR=parts/inspector/mw-inspector"])
        (self.root / "parts/server/mw-mcp").unlink()
        self.execute("assemble", "parts", expect=1)

    def test_prune_keeps_external_only(self):
        release = self.root / "target/aarch64-apple-darwin/release"
        for f in ["deps/libserde-1.rlib", "deps/libmw_world-1.rlib", "deps/mw_game-2",
                  ".fingerprint/mw-world-1/x", ".fingerprint/serde-1/x", "mw-game"]:
            (release / f).parent.mkdir(parents=True, exist_ok=True)
            (release / f).write_text("x")
        self.execute("prune_deps", "target", "missing")
        left = sorted(str(p.relative_to(release)) for p in release.rglob("*") if p.is_file())
        self.assertEqual(left, [".fingerprint/serde-1/x", "deps/libserde-1.rlib"])

    def test_executable_suffix(self):
        self.env["RUNNER_OS"] = "Windows"
        for step in ["client", "server", "mcp"]:
            self.execute("native", step)
        self.assertEqual((self.root / "env").read_text().splitlines(), [
            "EXE=client/target/release/mw-game.exe", "SRV=network/target/release/mw-network.exe",
            "MCP=network/target/release/mw-mcp.exe",
        ])
