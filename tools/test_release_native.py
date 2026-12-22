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
    client) name=mw-game; dst=target; [[ "$*" != *mw-inspector* ]] || name=mw-inspector ;;
    network) name=mw-network; dst=target ;;
    *) name=mw-mcp; dst=network/target ;;
esac
if [[ "$RUNNER_OS" == macOS ]]; then
    # 通用包每个工作区只调一次，两个目标都要实际请求。
    for arch in aarch64-apple-darwin x86_64-apple-darwin; do
        mkdir -p "$dst/$arch/release"
        cp "$FAKE" "$dst/$arch/release/$name"
    done
    [[ " $* " == *" --target aarch64-apple-darwin "* ]]
    [[ " $* " == *" --target x86_64-apple-darwin "* ]]
    exit 0
fi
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
        for script in ["native.sh", "package.sh", "server_package.sh", "开服说明.txt"]:
            shutil.copy(RELEASE / script, root / "tools/release")
        for directory in ["client", "network", "bin"]:
            (root / directory).mkdir()
        self.script("tools/verify_server.sh", 'test -x "$1"')
        self.script("bin/program", BIN)
        self.script("bin/cargo", CARGO)
        self.script("bin/lipo", 'test -x "$4" && test -x "$5" && cp "$FAKE" "$3"')
        self.script("bin/rustup", 'test "$2" = add')
        self.script("bin/codesign", 'test -x "$4"')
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
        for step in ["test", "client", "inspector", "server", "mcp"]:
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
            for name in ["mw-game", "mw-network", "mw-mcp", "mw-inspector"]:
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

    def test_universal_builds(self):
        self.env["RUNNER_OS"] = "macOS"
        for step in ["client", "server", "mcp"]:
            self.execute("native", step)
        self.assertEqual(len((self.root / "commands").read_text().splitlines()), 3)
        self.assertEqual((self.root / "env").read_text().splitlines(),
                         ["EXE=client/target/mw-game-universal", "SRV=network/target/mw-network-universal",
                          "MCP=network/target/mw-mcp-universal"])
        self.env.update(x.split("=", 1) for x in (self.root / "env").read_text().splitlines())
        self.script("bin/ditto", 'test -x "$4/mw-mcp" || test -x "$4/mw-server"')
        for f in ["assets/fonts/font", "assets/packs/default/index", "assets/packs/modern/pack.json",
                  "docs/guides/devtools.md", "README.txt", "THIRD_PARTY_LICENSES.txt"]:
            (self.root / f).parent.mkdir(parents=True, exist_ok=True)
            (self.root / f).write_text("fixture")
        self.execute("package", "bundle", "README.txt", "build test")

    def test_executable_suffix(self):
        self.env["RUNNER_OS"] = "Windows"
        for step in ["client", "server", "mcp"]:
            self.execute("native", step)
        self.assertEqual((self.root / "env").read_text().splitlines(), [
            "EXE=client/target/release/mw-game.exe", "SRV=network/target/release/mw-network.exe",
            "MCP=network/target/release/mw-mcp.exe",
        ])
