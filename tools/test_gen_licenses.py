import unittest

from gen_licenses import render


class RenderTest(unittest.TestCase):
    def test_same_text_is_listed_once_and_missing_files_use_standard_text(self):
        text, missing = render([
            ("a", "1.0.0", "MIT", None, [("LICENSE", "same\r\n")], []),
            ("e", "1.0.0", "Apache-2.0", None, [("LICENSE", "Apache License\nVersion 2.0")], []),
            ("b", "1.0.0", "MIT", None, [("LICENSE", "same\n")], []),
            ("c", "1.0.0", "MIT OR Apache-2.0", None, [], []),
            ("d", "1.0.0", "Other", None, [], []),
        ])
        self.assertEqual(text.count("\nsame\n"), 1)
        self.assertIn("c 1.0.0  MIT OR Apache-2.0    [2]", text)
        self.assertEqual(missing, ["d 1.0.0"])


if __name__ == "__main__":
    unittest.main()
