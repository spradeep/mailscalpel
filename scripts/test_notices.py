# SPDX-License-Identifier: MPL-2.0
"""Tests for stable comparison of generated licence notices."""

import tempfile
import unittest
from pathlib import Path

from check_notices import sections


class NoticeComparisonTests(unittest.TestCase):
    def test_section_order_does_not_change_content(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            left = Path(directory) / "left.md"
            right = Path(directory) / "right.md"
            left.write_text("# Notices\n\n## A\ntext A\n\n## B\ntext B\n")
            right.write_text("# Notices\n\n## B\ntext B\n## A\ntext A\n\n")
            self.assertEqual(sections(left), sections(right))

    def test_changed_licence_text_is_detected(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            left = Path(directory) / "left.md"
            right = Path(directory) / "right.md"
            left.write_text("# Notices\n\n## A\noriginal\n")
            right.write_text("# Notices\n\n## A\naltered\n")
            self.assertNotEqual(sections(left), sections(right))


if __name__ == "__main__":
    unittest.main()
