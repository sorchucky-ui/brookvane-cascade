#!/usr/bin/env python3
"""Check documented CLI output, local Markdown links and example schemas."""
import json
import os
import re
import subprocess
import sys
from pathlib import Path

from jsonschema import Draft202012Validator

ROOT = Path(__file__).resolve().parent.parent
FENCE = chr(96) * 3


def main():
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
    if not target.is_absolute():
        target = ROOT / target
    binary = target / "debug" / (
        "brookvane-cascade.exe" if os.name == "nt" else "brookvane-cascade"
    )
    errors = []
    schema = json.loads((ROOT / "docs/model.schema.json").read_text(encoding="utf-8"))
    Draft202012Validator.check_schema(schema)
    validator = Draft202012Validator(schema)
    for path in sorted((ROOT / "examples").glob("*.json")):
        for error in validator.iter_errors(json.loads(path.read_text(encoding="utf-8"))):
            errors.append(f"{path.name}: {error.message}")

    for version in (1, 2):
        versioned = json.loads(
            (ROOT / f"docs/model.v{version}.schema.json").read_text(encoding="utf-8")
        )
        Draft202012Validator.check_schema(versioned)
        version_validator = Draft202012Validator(versioned)
        for path in sorted((ROOT / "examples").glob("*.json")):
            data = json.loads(path.read_text(encoding="utf-8"))
            if data.get("schema_version") == version:
                for error in version_validator.iter_errors(data):
                    errors.append(f"{path.name} (v{version}): {error.message}")

    pattern = re.compile(
        r"<!-- output: (.*?) -->\n" + FENCE + r"text\n(.*?)" + FENCE, re.S
    )
    files = subprocess.check_output(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard", "*.md"],
        cwd=ROOT,
        text=True,
    ).splitlines()
    for name in sorted(set(files)):
        path = ROOT / name
        text = path.read_text(encoding="utf-8")
        matches = list(pattern.finditer(text))
        if text.count("<!-- output:") != len(matches):
            errors.append(f"{name}: malformed output marker")
        for match in matches:
            result = subprocess.run(
                [str(binary)] + match.group(1).split(),
                cwd=ROOT,
                capture_output=True,
                text=True,
                encoding="utf-8",
            )
            if result.returncode not in (0, 1, 3) or result.stdout != match.group(2):
                errors.append(f"{name}: documented output differs for {match.group(1)}")
        for link in re.findall(r"\]\(([^)\s]+)\)", text):
            if re.match(r"[a-zA-Z][a-zA-Z0-9+.-]*:", link) or link.startswith("#"):
                continue
            dest = link.split("#", 1)[0]
            if dest and not (path.parent / dest).exists():
                errors.append(f"{name}: broken local link {link}")
    if errors:
        print("\n".join(errors), file=sys.stderr)
        return 1
    print("Documentation checks passed.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
