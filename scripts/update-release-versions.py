#!/usr/bin/env python3
"""Update local package versions without re-resolving registry dependencies."""

import re
import sys
from pathlib import Path


def update_manifest(path: Path, package_name: str, version: str) -> str:
    text = path.read_text()
    match = re.search(r"(?ms)^\[package\]\s*(.*?)(?=^\[|\Z)", text)
    if match is None:
        raise SystemExit(f"Could not find [package] section in {path}")

    section = match.group(1)
    name = re.search(r'(?m)^name\s*=\s*"([^"]+)"', section)
    if name is None or name.group(1) != package_name:
        raise SystemExit(f"Expected package {package_name} in {path}")

    updated, count = re.subn(
        r'(?m)^(version\s*=\s*)"[^"\n]+"',
        rf'\g<1>"{version}"',
        section,
        count=1,
    )
    if count != 1:
        raise SystemExit(f"Could not find package version in {path}")
    return text[: match.start(1)] + updated + text[match.end(1) :]


def update_lockfile(path: Path, package_names: set[str], version: str) -> str:
    text = path.read_text()
    package_blocks = re.compile(r"(?ms)^\[\[package\]\]\n.*?(?=^\[\[package\]\]|\Z)")
    updated = text
    counts = {name: 0 for name in package_names}

    for match in reversed(list(package_blocks.finditer(text))):
        block = match.group(0)
        name = re.search(r'(?m)^name\s*=\s*"([^"]+)"$', block)
        if name is None or name.group(1) not in package_names:
            continue
        if re.search(r"(?m)^source\s*=", block):
            continue

        package_name = name.group(1)
        block, count = re.subn(
            r'(?m)^(version\s*=\s*)"[^"\n]+"',
            rf'\g<1>"{version}"',
            block,
            count=1,
        )
        if count != 1:
            raise SystemExit(f"Could not update {package_name} in {path}")
        updated = updated[: match.start()] + block + updated[match.end() :]
        counts[package_name] += 1

    missing = [name for name, count in counts.items() if count != 1]
    if missing:
        raise SystemExit(f"Expected one local package entry for {missing} in {path}")
    return updated


def main() -> None:
    if len(sys.argv) != 2 or re.fullmatch(r"\d+\.\d+\.\d+", sys.argv[1]) is None:
        raise SystemExit("Usage: update-release-versions.py MAJOR.MINOR.PATCH")
    version = sys.argv[1]

    updates = [
        (Path("Cargo.toml"), update_manifest(Path("Cargo.toml"), "gpui-pass-core", version)),
        (Path("desktop/Cargo.toml"), update_manifest(Path("desktop/Cargo.toml"), "gpui-pass", version)),
        (Path("Cargo.lock"), update_lockfile(Path("Cargo.lock"), {"gpui-pass-core"}, version)),
        (
            Path("desktop/Cargo.lock"),
            update_lockfile(Path("desktop/Cargo.lock"), {"gpui-pass", "gpui-pass-core"}, version),
        ),
    ]
    for path, text in updates:
        path.write_text(text)
    print(f"Updated local package versions to {version} without re-resolving dependencies.")


if __name__ == "__main__":
    main()
