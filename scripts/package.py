# SPDX-License-Identifier: MPL-2.0
"""Package the two release binaries and documents using Python's standard library."""

from hashlib import sha256
from pathlib import Path
from subprocess import check_output
from sys import platform
from zipfile import ZIP_DEFLATED, ZipFile


def output(*args: str) -> str:
    return check_output(args, text=True).strip()


root = Path(__file__).resolve().parents[1]
target = output("rustc", "-vV").split("host: ", 1)[1].splitlines()[0]
commit = output("git", "rev-parse", "HEAD")
name = f"mailbox-toolkit-p0.0-{target}"
dist = root / "dist"
dist.mkdir(exist_ok=True)
archive = dist / f"{name}.zip"
suffix = ".exe" if platform == "win32" else ""
files = [
    root / "target" / "release" / f"mailbox-cli{suffix}",
    root / "target" / "release" / f"mailbox-gui{suffix}",
    root / "LICENSE",
    root / "README.md",
    root / "THIRD_PARTY_NOTICES.md",
]
for file in files:
    if not file.is_file():
        raise SystemExit(f"Missing package input: {file}")

metadata = f"commit={commit}\ntoolchain={output('rustc', '--version')}\ntarget={target}\n"
with ZipFile(archive, "w", compression=ZIP_DEFLATED) as bundle:
    for file in files:
        bundle.write(file, file.name)
    bundle.writestr("BUILD-METADATA.txt", metadata)

expected = {file.name for file in files} | {"BUILD-METADATA.txt"}
with ZipFile(archive) as bundle:
    if set(bundle.namelist()) != expected:
        raise SystemExit("Archive member list does not match package inputs")
    bad_member = bundle.testzip()
    if bad_member is not None:
        raise SystemExit(f"Corrupt archive member: {bad_member}")

digest = sha256(archive.read_bytes()).hexdigest()
(dist / f"{name}.zip.sha256").write_text(f"{digest}  {archive.name}\n")
print(archive)
