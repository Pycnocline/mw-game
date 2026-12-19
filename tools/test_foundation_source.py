"""规则库正式代码的墙钟、线程与测试边界。"""

from pathlib import Path
import unittest

import check_structure as checks


def failures(source):
    return list(checks.source_errors(Path("crates/mw-power/src/lib.rs"), source.encode()))


class RuleSourceTests(unittest.TestCase):
    def test_imports_and_qualified_paths(self):
        for code in (
            "use std::time::Instant as Clock; fn run() { Clock::now(); }",
            "use std::{time::{SystemTime as Clock, Duration}}; fn run() { Clock::now(); }",
            "use std::thread as workers; fn run() { workers::spawn(|| {}); }",
            "use std::thread::{self, spawn as start}; fn run() { start(|| {}); }",
            "use std::thread as t; use t::{spawn}; fn run() { spawn(|| {}); }",
            "use crate::GameTime as Instant; fn run() { std::time::Instant::now(); }",
            "fn run() { <std::time::Instant>::now(); }",
            "fn run() { std::thread::r#spawn(|| ()); }",
            "fn run() { use std::time::Instant as T; T:: /* note */ now(); }",
            "fn run() { std::thread::scope(|_| {}); }",
            "use std::thread as workers; fn run() { workers::scope(|_| {}); }",
            "use std::thread::{self, scope as run_scoped}; fn run() { run_scoped(|_| {}); }",
            "use std::thread as t; use t::{scope}; fn run() { scope(|_| {}); }",
            "fn run() { std::thread::r#scope(|_| {}); }",
        ):
            with self.subTest(code=code):
                self.assertEqual(len(failures(code)), 1)

    def test_thread_scope_rejected_in_rule_crates_and_allowed_in_tests(self):
        self.assertFalse(failures("""
            #[cfg(test)] mod tests { fn check() { std::thread::scope(|_| {}); } }
            fn run() { use crate::region::scope; scope(); }
        """))
        errs = list(checks.source_errors(
            Path("crates/mw-telemetry/src/lib.rs"),
            b"fn run() { std::thread::scope(|_| {}); }",
        ))
        self.assertEqual(len(errs), 1)
        self.assertIn("thread::scope", errs[0])

    def test_aliases_stay_in_their_scope(self):
        self.assertFalse(failures("""
            mod timing { use std::time::Instant as Clock; fn age(t: Clock) {} }
            mod sim { use crate::GameTime as Clock; fn step() { Clock::now(); } }
            fn run() { use crate::actors::{spawn, Player}; spawn(Player); }
        """))
        self.assertTrue(failures("fn run() { Clock::now(); } use std::time::Instant as Clock;"))

    def test_test_only_imports_methods_and_blocks(self):
        for item in (
            "#[cfg(test)] use std::thread::spawn;",
            "#[cfg(test)] pub(crate) use std::thread::{spawn, sleep};",
            "#[cfg(test)] impl Helper { fn time() { Instant::now(); } }",
            "#[cfg(test)] mod inner { fn run() { SystemTime::now(); } }",
            "#[test] #[allow(unused)] fn case() { std::thread::spawn(|| {}); }",
            "mod checks { #![allow(dead_code)] #![cfg(test)] fn f(){ Instant::now(); } }",
        ):
            with self.subTest(item=item):
                self.assertFalse(failures(item))
                self.assertEqual(len(failures(item + " fn run() { Instant::now(); }")), 1)
        self.assertFalse(failures("#![allow(dead_code)] #![cfg(test)] fn f(){ Instant::now(); }"))

    def test_only_unconditional_test_guards_exempt_code(self):
        for guard in ("#[cfg(not(test))]", "#[cfg(any(test, unix))]", "#[cfg(test)] mod tests;"):
            with self.subTest(guard=guard):
                self.assertTrue(failures(guard + " fn run() { SystemTime::now(); }"))

    def test_example_text_cannot_create_aliases_or_test_guards(self):
        self.assertFalse(failures('''
            /* use std::time::Instant as Clock; /* comment */ */
            const HELP: &str = r##"use std::thread::{spawn};"##;
            fn run() { Clock::now(); }
        '''))
        self.assertTrue(failures('const HELP: &str = "#[cfg(test)]"; fn f(){ Instant::now(); }'))


if __name__ == "__main__":
    unittest.main()
