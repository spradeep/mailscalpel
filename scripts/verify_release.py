# SPDX-License-Identifier: MPL-2.0
"""Check the six versioned release assets before creating a draft Release."""

import argparse
import json
import re
import stat
from pathlib import Path
from zipfile import ZipFile

from package import file_sha256


def verify_packages(dist: Path, version: str) -> int:
    targets = {
        "x86_64-unknown-linux-gnu",
        "x86_64-pc-windows-msvc",
        "aarch64-apple-darwin",
    }
    profiles = {"standard", "compact"}
    expected = {(target, profile) for target in targets for profile in profiles}
    seen = set()
    for report_path in dist.glob(f"footprint-{version}-*.json"):
        report = json.loads(report_path.read_text())
        target = report["target_triple"]
        profile = report["build_profile"]
        pair = (target, profile)
        if pair not in expected or pair in seen or report["version"] != version:
            raise SystemExit(f"Unexpected or duplicate footprint report: {report_path}")
        seen.add(pair)
        archive_name = f"mailscalpel-{version}-{target}-{profile}.zip"
        archive = dist / archive_name
        checksum = dist / f"{archive_name}.sha256"
        if not archive.is_file() or not checksum.is_file():
            raise SystemExit(f"Missing archive or checksum for {pair}")
        digest = file_sha256(archive)
        if (report["archive"]["sha256"] != digest
                or report["archive"]["file"] != archive_name
                or checksum.read_text().strip() != f"{digest}  {archive_name}"):
            raise SystemExit(f"Checksum mismatch for {archive_name}")
        suffix = ".exe" if "windows" in target else ""
        with ZipFile(archive) as bundle:
            names = set(bundle.namelist())
            if not {f"mailscalpel{suffix}", f"mailscalpel-cli{suffix}", "LICENSE", "README.md", "THIRD_PARTY_NOTICES.md", "BUILD-METADATA.txt"} <= names:
                raise SystemExit(f"Incomplete product ZIP: {archive_name}")
            if bundle.testzip() is not None:
                raise SystemExit(f"Corrupt product ZIP: {archive_name}")
            if "windows" not in target:
                for binary in ("mailscalpel", "mailscalpel-cli"):
                    if not bundle.getinfo(binary).external_attr >> 16 & stat.S_IXUSR:
                        raise SystemExit(f"Missing executable permission: {archive_name}/{binary}")
    if seen != expected:
        raise SystemExit(f"Missing release targets: {sorted(expected - seen)}")
    return len(seen)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--version", required=True)
    args = parser.parse_args()
    if not re.fullmatch(r"v\d+\.\d+\.\d+(?:-[A-Za-z0-9.-]+)?", args.version):
        parser.error("expected a v-prefixed semantic version tag")
    count = verify_packages(Path("dist"), args.version)
    print(f"Verified {count} MailScalpel {args.version} packages")


if __name__ == "__main__":
    main()
