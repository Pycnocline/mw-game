import contextlib
import io
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import check_names as names


class NamingTests(unittest.TestCase):
    rules = {6: {names.fingerprint("zq403x")}, 3: {names.fingerprint("q8y")}}

    def test_variants(self):
        for sample in ("Zq403X", "ＺＱ４０３Ｘ", "Z-q 40_3X", "zq\u200b403x",
                       "%7Aq403x", "zq&#52;03x", "示例Q-8-Y工作站"):
            with self.subTest(sample=sample):
                self.assertTrue(names.matches(sample, self.rules))

    def test_normal_identifier(self):
        for sample in ("mw-game", "订单回放", "aq8y1", "q8yellow", "mq8y"):
            self.assertFalse(names.matches(sample, self.rules))

    def test_report_omits_match(self):
        log = io.StringIO()
        with contextlib.redirect_stderr(log):
            self.assertEqual(names.check("输入", "第一行\nzq403x", self.rules), 1)
        self.assertNotIn("zq403x", log.getvalue())
        self.assertIn("第 2 行", log.getvalue())

    def test_file_path_and_body(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / "zq403x.md").write_text("q8y", encoding="utf-8")
            log = io.StringIO()
            with patch.object(names, "ROOT", root), contextlib.redirect_stderr(log):
                self.assertEqual(names.project(self.rules), 2)
            self.assertNotIn("zq403x", log.getvalue())

    def test_windows_reserved_file_names(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for name in ("aux.json", "CON", "com1.tar.gz", "auxiliary.txt", "plant_aux.json"):
                (root / name).write_text("", encoding="utf-8")
            found = names.inspect_files(sorted(root.iterdir()), root=root, rules=self.rules)
            self.assertEqual([line.split()[0] for line in found], ["CON", "aux.json", "com1.tar.gz"])

    def test_build_outputs_and_locks_are_scoped_to_workspaces(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for prefix in ("", "network", "network/src"):
                path = root / prefix
                (path / "target").mkdir(parents=True)
                (path / "target/example.rs").write_text("q8y", encoding="utf-8")
                (path / "Cargo.lock").write_text("q8y", encoding="utf-8")
            (root / "network/src/zq403x.rs").write_text("q8y", encoding="utf-8")
            with patch.object(names, "ROOT", root), contextlib.redirect_stderr(io.StringIO()):
                files = set(names.project_files())
                self.assertNotIn(root / "target/example.rs", files)
                self.assertNotIn(root / "network/target/example.rs", files)
                self.assertIn(root / "network/src/target/example.rs", files)
                # 源码子目录中的锁文件和目标目录仍检查，另有路径和正文各一处。
                self.assertEqual(names.project(self.rules), 4)

    def test_parallel_scans_preserve_order_counts_and_rule_scope(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / ".git").write_text("gitdir: /q8y/tree", encoding="utf-8")
            for i in range(67):
                (root / f"doc-{i:02}.md").write_text("zq403x\n正常\nzq403x", encoding="utf-8")
            (root / "zq403x.bin").write_bytes(b"\xff")
            results = []
            with patch.object(names, "ROOT", root):
                for jobs in (1, 2):
                    log = io.StringIO()
                    with contextlib.redirect_stderr(log):
                        count = names.project(self.rules, jobs)
                    self.assertEqual(count, 135)
                    results.append(log.getvalue())
                with contextlib.redirect_stderr(io.StringIO()):
                    self.assertEqual(names.project({5: {names.fingerprint("q8yyy")}}), 0)
            self.assertEqual(*results)
            self.assertIn("doc-66.md 第 3 行", results[0])
            self.assertNotIn("zq403x", results[0])

    def test_parallel_read_error_is_not_lost(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            with patch.object(names, "ROOT", root), patch.object(names, "project_files",
                    return_value=iter([root / "gone.rs"])):
                with self.assertRaises(FileNotFoundError):
                    names.project(self.rules, 2)

    def test_event_fields(self):
        change = {"title": "甲", "body": "乙", "head": {"ref": "丙"}}
        event = {"pull_request": change}
        self.assertEqual([s for _, s in names.event_text(event)], ["甲", "乙", "丙"])
        event["comment"] = {"body": "丁"}
        self.assertEqual(list(names.event_text(event)), [("body", "丁")])
        for obj in ("release", "issue", "review"):
            self.assertEqual(list(names.event_text({obj: {"body": "戊"}})), [("body", "戊")])
        self.assertEqual(list(names.event_text({"commits": [{"message": "己"}]})), [("提交", "己")])

    def test_active_rules_and_project_language(self):
        rules = names.read_rules(names.RULES)
        self.assertFalse(names.matches("mw-game 第一人称体素工业沙盒", rules))
        self.assertIn(3, rules)


class AttributionTests(unittest.TestCase):
    target = "[zq403x](https://example.test/dev)"
    session = "Zq403x-Session: https://example.test/session_"
    header = '<!-- zq403x-attribution: {"login":'
    project = "https://example.test/project/"
    author = "Co-Authored-By: Zq403x Developer <dev@example.test>"
    rules = NamingTests.rules

    def setUp(self):
        self.footer = "_Generated with " + self.target + "_"
        self.credit = (self.header + '"demo"} -->\n'
                       + "_Requested by **Demo** · [project thread]("
                       + self.project + "chan_ab12?thread=cmsg_cd34)_\n")
        for key, value in (
            ("TOOL_CREDITS", {names.fingerprint(self.target)}),
            ("SESSION_PREFIXES", {names.fingerprint(self.session.casefold())}),
            ("BODY_SESSION_PREFIXES", {names.fingerprint("https://example.test/s_")}),
            ("AUTOMATION_BRANCH", names.fingerprint("auto")),
            ("REQUEST_HEADER", names.fingerprint(self.header + "\n" + self.project)),
        ):
            helper = patch.object(names, key, value)
            helper.start()
            self.addCleanup(helper.stop)

    def reports(self, event):
        log = io.StringIO()
        with contextlib.redirect_stderr(log):
            for label, text in names.event_text(event):
                names.check(label, text, self.rules)
        return log.getvalue().splitlines()

    def test_collaboration_only(self):
        for key in ("issue", "pull_request", "comment", "review"):
            for word in ("by", "with"):
                body = f"修订\r\n\r\n---\r\n_Generated {word} {self.target}_\r\n\r\n"
                self.assertEqual(self.reports({key: {"body": body}}), [])
        self.assertEqual(self.reports({"review": {"body": "🤖 Generated with " + self.target}}), [])
        self.assertEqual(self.reports({
            "comment": {"body": self.footer}, "pull_request": {"title": "zq403x"}
        }), [])

    def test_header_requires_both_lines_and_preserves_line_numbers(self):
        body = self.credit + "\n正文 zq403x\n\n" + self.footer
        self.assertEqual(self.reports({"issue": {"body": body}}), ["body 第 4 行需复核独立命名"])
        for bad in (self.credit.splitlines()[0], self.credit.replace("test/", "test.evil/"),
                    "普通段落\n" + self.credit, self.credit.replace(")_", "?extra=1)_")):
            self.assertTrue(self.reports({"pull_request": {"body": bad}}))

    def test_unknown_links_and_ordinary_text_still_fail(self):
        for bad in ("正文 " + self.footer, self.footer + " 后记", self.footer + "\n后记",
                    self.footer[:-2], self.footer.replace("dev)", "dev?extra=1)"),
                    self.footer.replace("example.test", "example.test.evil"),
                    self.footer.replace("zq403x", "q8y"), self.author, self.session + "ABC"):
            with self.subTest(bad=bad):
                self.assertTrue(self.reports({"comment": {"body": bad}}))

    def test_body_session_link_and_automation_branch(self):
        link = "https://example.test/s_ab12"
        self.assertEqual(self.reports({"pull_request": {"body": "修订\n\n" + self.footer + "\n\n" + link}}), [])
        self.assertTrue(self.reports({"pull_request": {"body": link + " zq403x"}}))
        self.assertTrue(self.reports({"pull_request": {"body": "zq403x\n" + link}}))
        ref = lambda value: {"pull_request": {"head": {"ref": value}}}
        self.assertEqual(self.reports(ref("auto/topic-1")), [])
        self.assertEqual(self.reports(ref("fix/auto")), [])
        self.assertEqual(len(self.reports(ref("auto/zq403x"))), 1)
        self.assertEqual(len(self.reports(ref("zq403x/topic"))), 1)

    def test_commit_trailers_and_subject(self):
        def commit(text):
            return self.reports({"commits": [{"message": text}]})

        suffix = self.author + "\n" + self.author.lower() + "\n" + self.session + "ab12"
        self.assertEqual(commit("修复\n\n" + self.credit + "正文\n" + self.footer + "\n\n" + suffix), [])
        self.assertEqual(commit("zq403x\n\n" + suffix), ["提交 第 1 行需复核独立命名"])
        self.assertEqual(commit("\n" + self.author), ["提交 第 2 行需复核独立命名"])
        mixed = "修复\n\n" + self.author + "\nSigned-off-by: User <test@example.test>"
        self.assertEqual(commit(mixed), [])
        self.assertEqual(commit(mixed + "\nNotes: zq403x"), ["提交 第 5 行需复核独立命名"])
        # 压缩合并的提交：子提交的署名尾注后面紧跟下一条子提交，放行；后面跟普通正文仍然检查。
        squash = "合并\n\n* 一\n\n正文\n\n" + self.author + "\n" + self.session + "ab12\n\n* 二\n\n正文"
        self.assertEqual(commit(squash), [])
        self.assertTrue(commit(squash.replace("* 二", "后记")))
        self.assertTrue(commit(squash + " zq403x"))
        # 最后一条子提交和共同作者之间的短横线分隔行不挡住署名尾注。
        tail = "合并\n\n* 一\n\n" + self.author + "\n" + self.session + "ab12\n\n---------\n\n" + self.author
        self.assertEqual(commit(tail), [])
        self.assertTrue(commit(tail.replace("* 一", "zq403x")))
        self.assertTrue(commit("合并\n\n正文\n" + self.author + "\n\n---------"))
        # 正文末尾的会话链接、分隔线、工具署名。
        link = "https://example.test/s_ab12"
        self.assertEqual(self.reports({"pull_request": {"body": "修订\n\n" + link + "\n\n---\n" + self.footer}}), [])
        self.assertTrue(self.reports({"pull_request": {"body": "zq403x\n---\n" + self.footer}}))
        for bad in (self.author, self.footer, "内容\n" + self.author + "\n后记",
                    "内容\n" + self.author + " 附言", "内容\n" + self.session + "ab?x=1"):
            self.assertTrue(commit(bad))

    def test_release_title_branch_and_files_keep_full_checks(self):
        f = self.footer
        self.assertEqual(len(self.reports({"release": {"name": f, "body": f}})), 2)
        self.assertEqual(len(self.reports({
            "pull_request": {"title": f, "head": {"ref": f}, "body": f}
        })), 2)
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / "README.md").write_text(f, encoding="utf-8")
            with patch.object(names, "ROOT", root), contextlib.redirect_stderr(io.StringIO()):
                self.assertEqual(names.project(self.rules), 1)


if __name__ == "__main__":
    unittest.main()
