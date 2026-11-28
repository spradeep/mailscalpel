# SPDX-License-Identifier: MPL-2.0
"""Package a P0.0 profile and report its directly observable footprint."""

import argparse
import json
import os
import platform
import re
import shutil
import stat
import subprocess
from hashlib import sha256
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile


def command(*args: str) -> str:
    return subprocess.check_output(args, text=True).strip()


def optional_command(*args: str) -> str | None:
    try:
        return command(*args)
    except (OSError, subprocess.CalledProcessError):
        return None


def parse_linux_needed(output: str) -> list[str]:
    return re.findall(r"\(NEEDED\).*?\[(.*?)\]", output)


def parse_minimum_glibc(output: str) -> str | None:
    versions = [tuple(map(int, match)) for match in re.findall(r"GLIBC_(\d+)\.(\d+)", output)]
    if not versions:
        return None
    major, minor = max(versions)
    return f"{major}.{minor}"


def linux_dependencies(binary: Path) -> tuple[list[str] | None, str]:
    if not shutil.which("readelf"):
        return None, "readelf unavailable"
    output = optional_command("readelf", "-d", str(binary))
    if output is None:
        return None, "readelf -d failed"
    return parse_linux_needed(output), "readelf -d NEEDED"


def macos_dependencies(binary: Path) -> tuple[list[str] | None, str]:
    if not shutil.which("otool"):
        return None, "otool unavailable"
    output = optional_command("otool", "-L", str(binary))
    if output is None:
        return None, "otool -L failed"
    return [line.strip().split(" (", 1)[0] for line in output.splitlines()[1:]], "otool -L"


def windows_dependencies(binary: Path) -> tuple[list[str] | None, str]:
    if not shutil.which("dumpbin"):
        return None, "dumpbin unavailable on PATH"
    output = optional_command("dumpbin", "/DEPENDENTS", str(binary))
    if output is None:
        return None, "dumpbin /DEPENDENTS failed"
    return re.findall(r"(?im)^\s*([\w.-]+\.dll)\s*$", output), "dumpbin /DEPENDENTS"


def minimum_glibc(binary: Path) -> str | None:
    if not shutil.which("readelf"):
        return None
    output = optional_command("readelf", "--version-info", "--wide", str(binary))
    if output is None:
        return None
    return parse_minimum_glibc(output)


def file_sha256(path: Path) -> str:
    digest = sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--profile", choices=("release", "compact"), required=True)
    parser.add_argument("--version", default="dev", help="Archive version label, such as v0.0.1-alpha.1")
    args = parser.parse_args()
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]*", args.version):
        parser.error("--version must be a simple filename-safe label")

    root = Path(__file__).resolve().parents[1]
    rustc_details = command("rustc", "-vV")
    target = rustc_details.split("host: ", 1)[1].splitlines()[0]
    toolchain = rustc_details.splitlines()[0]
    commit = command("git", "rev-parse", "HEAD")
    profile_name = "standard" if args.profile == "release" else "compact"
    archive_name = f"mailscalpel-{args.version}-{target}-{profile_name}.zip"
    dist = root / "dist"
    dist.mkdir(exist_ok=True)
    archive = dist / archive_name
    suffix = ".exe" if os.name == "nt" else ""
    binaries = {
        name: root / "target" / args.profile / f"{name}{suffix}"
        for name in ("mailscalpel-cli", "mailscalpel")
    }
    files = [
        *binaries.values(),
        root / "LICENSE",
        root / "README.md",
        root / "THIRD_PARTY_NOTICES.md",
    ]
    for file in files:
        if not file.is_file():
            raise SystemExit(f"Missing package input: {file}")

    metadata = (
        f"product=MailScalpel\n"
        f"version={args.version}\n"
        f"commit={commit}\n"
        f"toolchain={toolchain}\n"
        f"target={target}\n"
        f"build_profile={profile_name}\n"
        f"cargo_profile={args.profile}\n"
    )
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
        if os.name != "nt":
            for binary in binaries.values():
                mode = bundle.getinfo(binary.name).external_attr >> 16
                if not mode & stat.S_IXUSR:
                    raise SystemExit(f"Archive lost executable permission: {binary.name}")

    digest = file_sha256(archive)
    (dist / f"{archive_name}.sha256").write_text(f"{digest}  {archive_name}\n")

    system = platform.system()
    measured = {}
    for name, binary in binaries.items():
        if system == "Linux":
            dependencies, method = linux_dependencies(binary)
            glibc = minimum_glibc(binary)
        elif system == "Darwin":
            dependencies, method = macos_dependencies(binary)
            glibc = None
        elif system == "Windows":
            dependencies, method = windows_dependencies(binary)
            glibc = None
        else:
            dependencies, method, glibc = None, "unsupported host", None
        measured[name] = {
            "bytes": binary.stat().st_size,
            "direct_dynamic_dependencies": dependencies,
            "dependency_inspection": method,
            "minimum_required_glibc_version": glibc,
        }

    report = {
        "schema_version": 1,
        "product": "MailScalpel",
        "version": args.version,
        "commit_sha": commit,
        "rust_toolchain": toolchain,
        "target_triple": target,
        "host_os": system,
        "host_architecture": platform.machine(),
        "build_profile": profile_name,
        "cargo_profile": args.profile,
        "profile_settings": (
            {"opt_level": 3, "lto": "thin", "codegen_units": "default", "strip": "symbols"}
            if args.profile == "release"
            else {"opt_level": "z", "lto": "fat", "codegen_units": 1, "strip": "symbols"}
        ),
        "executables": measured,
        "archive": {"file": archive_name, "bytes": archive.stat().st_size, "sha256": digest},
        "memory": {
            "rss_kib": None,
            "pss_kib": None,
            "private_kib": None,
            "note": "Not measured by this CI packaging job",
        },
    }
    report_name = f"footprint-{args.version}-{target}-{profile_name}.json"
    (dist / report_name).write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")

    summary_path = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary_path:
        with Path(summary_path).open("a", encoding="utf-8") as summary:
            summary.write(f"### P0.0 footprint: {target}, {profile_name}\n\n")
            summary.write(f"Commit `{commit}` · Rust `{toolchain}`\n\n")
            summary.write("| Item | Bytes | Direct dependencies | Minimum glibc |\n")
            summary.write("| --- | ---: | --- | --- |\n")
            for name, item in measured.items():
                deps = ", ".join(item["direct_dynamic_dependencies"] or []) or item["dependency_inspection"]
                summary.write(
                    f"| {name} | {item['bytes']:,} | {deps} | "
                    f"{item['minimum_required_glibc_version'] or 'n/a'} |\n"
                )
            summary.write(f"| Archive | {archive.stat().st_size:,} | — | — |\n\n")
            summary.write(f"JSON: `{report_name}`. RSS, PSS and private memory were not measured.\n\n")
    print("FOOTPRINT_JSON=" + json.dumps(report, sort_keys=True, separators=(",", ":")))
    print(f"Wrote {archive} and {report_name}")


if __name__ == "__main__":
    main()
