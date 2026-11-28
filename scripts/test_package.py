# SPDX-License-Identifier: MPL-2.0
"""Small parser checks for the cross-platform footprint report."""

import unittest

from package import parse_linux_needed, parse_minimum_glibc


class FootprintParserTests(unittest.TestCase):
    def test_linux_needed_excludes_other_dynamic_entries(self) -> None:
        output = """
 0x0000000000000001 (NEEDED) Shared library: [libm.so.6]
 0x0000000000000001 (NEEDED) Shared library: [libc.so.6]
 0x000000000000000c (INIT) 0x1000
"""
        self.assertEqual(parse_linux_needed(output), ["libm.so.6", "libc.so.6"])

    def test_glibc_uses_numeric_version_order(self) -> None:
        output = "Name: GLIBC_2.9\nName: GLIBC_2.40\nName: GLIBC_2.34"
        self.assertEqual(parse_minimum_glibc(output), "2.40")
        self.assertIsNone(parse_minimum_glibc("Name: GLIBCXX_3.4"))


if __name__ == "__main__":
    unittest.main()
