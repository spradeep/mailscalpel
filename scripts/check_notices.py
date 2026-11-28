# SPDX-License-Identifier: MPL-2.0
"""Compare cargo-about notices while ignoring licence-section ordering."""

import argparse
import re
from collections import Counter
from pathlib import Path


def sections(path: Path) -> tuple[str, Counter[str]]:
    content = path.read_text(encoding="utf-8")
    blocks = re.split(r"(?=^## )", content, flags=re.MULTILINE)
    return blocks[0].strip(), Counter(block.strip() for block in blocks[1:])


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("committed", type=Path)
    parser.add_argument("generated", type=Path)
    args = parser.parse_args()
    committed = sections(args.committed)
    generated = sections(args.generated)
    if committed != generated or not committed[1]:
        raise SystemExit("Third-party notices differ from cargo-about output")
    print(f"Verified {sum(committed[1].values())} complete licence sections")


if __name__ == "__main__":
    main()
