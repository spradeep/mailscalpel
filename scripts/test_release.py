# SPDX-License-Identifier: MPL-2.0
"""Verify that release assembly rejects missing or altered assets."""

import json
import stat
import tempfile
import unittest
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

from package import file_sha256
from verify_release import verify_packages


TARGETS = (
    "x86_64-unknown-linux-gnu",
    "x86_64-pc-windows-msvc",
    "aarch64-apple-darwin",
)


def write_fixture(dist: Path) -> None:
    for target in TARGETS:
        for profile in ("standard", "compact"):
            name = f"mailscalpel-v0.0.1-alpha.1-{target}-{profile}.zip"
            archive = dist / name
            suffix = ".exe" if "windows" in target else ""
            with ZipFile(archive, "w", ZIP_DEFLATED) as bundle:
                for binary in (f"mailscalpel{suffix}", f"mailscalpel-cli{suffix}"):
                    info = ZipInfo(binary)
                    info.external_attr = (stat.S_IFREG | 0o755) << 16
                    bundle.writestr(info, b"synthetic executable")
                for text_file in ("LICENSE", "README.md", "THIRD_PARTY_NOTICES.md", "BUILD-METADATA.txt"):
                    bundle.writestr(text_file, "synthetic")
            digest = file_sha256(archive)
            (dist / f"{name}.sha256").write_text(f"{digest}  {name}\n")
            report = {
                "target_triple": target,
                "build_profile": profile,
                "version": "v0.0.1-alpha.1",
                "archive": {"file": name, "sha256": digest},
            }
            (dist / f"footprint-v0.0.1-alpha.1-{target}-{profile}.json").write_text(json.dumps(report))


class ReleaseVerificationTests(unittest.TestCase):
    def test_complete_set_passes(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            dist = Path(directory)
            write_fixture(dist)
            self.assertEqual(verify_packages(dist, "v0.0.1-alpha.1"), 6)

    def test_checksum_change_is_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            dist = Path(directory)
            write_fixture(dist)
            archive = next(dist.glob("*.zip"))
            with archive.open("ab") as stream:
                stream.write(b"modified")
            with self.assertRaisesRegex(SystemExit, "Checksum mismatch"):
                verify_packages(dist, "v0.0.1-alpha.1")


if __name__ == "__main__":
    unittest.main()
