"""决策、十二条标准、自查清单与评审模板应能互相定位。"""

import re
import unittest

from project_files import ROOT


DECISION = ROOT / "docs/decisions/0006-foundation.md"
STANDARDS = ROOT / "docs/standards"
CHECKLIST = STANDARDS / "checklist.md"
TOPICS = ("module", "time", "ids", "state", "events", "commands", "snapshots",
          "persistence", "threading", "performance", "extensibility", "testing")


def links(path):
    targets = re.findall(r"\]\(([^)#]+)(?:#[^)]*)?\)", path.read_text(encoding="utf-8"))
    return {(path.parent / target).resolve() for target in targets if "://" not in target}


class FoundationDocuments(unittest.TestCase):
    def test_each_topic_has_rules_and_examples(self):
        for topic in TOPICS:
            with self.subTest(topic=topic):
                text = (STANDARDS / (topic + ".md")).read_text(encoding="utf-8")
                for heading in ("必须", "禁止", "推荐"):
                    self.assertRegex(text, rf"(?m)^## {heading}[ \t]*\n\s*[^#\s]")
                for example in ("正例", "反例"):
                    self.assertRegex(text, rf"(?m)^\*\*{example}\*\*[^\S\n]*\S")

    def test_every_topic_is_reachable_from_review(self):
        templates = list(ROOT.glob("*/pull_request_template.md"))
        self.assertEqual(len(templates), 1)
        self.assertIn("docs/standards/checklist.md", templates[0].read_text(encoding="utf-8"))
        decision, checklist = links(DECISION), links(CHECKLIST)
        self.assertIn(CHECKLIST, decision)
        self.assertIn(DECISION, checklist)
        for topic in TOPICS:
            with self.subTest(topic=topic):
                document = STANDARDS / (topic + ".md")
                self.assertIn(document, decision)
                self.assertIn(document, checklist)
                self.assertIn(DECISION, links(document))
