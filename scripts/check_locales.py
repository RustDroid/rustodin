#!/usr/bin/env python3
"""Checks that the translations are complete and that the code uses real keys."""

import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LANGUAGES = ("en-US", "pt-BR")
# Prefixes of the keys that the code writes as string literals.
PREFIXES = ("gui", "cli", "log", "step", "context", "condition", "diagnosis")


def flatten(table, prefix=""):
    for key, value in table.items():
        path = f"{prefix}{key}"
        if isinstance(value, dict):
            yield from flatten(value, path + ".")
        else:
            yield path, value


def placeholders(value):
    return sorted(re.findall(r"\{(\w+)\}", str(value)))


def main():
    problems = []
    keys = {}
    names = sorted(p.name for p in (ROOT / "locales" / LANGUAGES[0]).glob("*.toml"))
    for name in names:
        tables = []
        for language in LANGUAGES:
            text = (ROOT / "locales" / language / name).read_text(encoding="utf-8")
            tables.append(dict(flatten(tomllib.loads(text))))
        first, second = tables
        for key in sorted(first.keys() ^ second.keys()):
            problems.append(f"{name}: {key} exists in one language only")
        for key in sorted(first.keys() & second.keys()):
            if placeholders(first[key]) != placeholders(second[key]):
                problems.append(f"{name}: {key} has different placeholders")
        if name != "errors.toml":
            keys |= first

    pattern = re.compile(r'"((?:%s)(?:\.[a-z0-9_]+)+)"' % "|".join(PREFIXES))
    used = set()
    for source in ROOT.glob("crates/*/src/**/*.rs"):
        for key in pattern.findall(source.read_text(encoding="utf-8")):
            used.add(key)
            if key not in keys:
                problems.append(f"{source.relative_to(ROOT)}: {key} is not translated")
    for key in sorted(keys):
        if key.startswith("gui.") and key != "gui.name" and key not in used:
            problems.append(f"gui.toml: {key} is not used")

    for problem in problems:
        print(problem)
    print(f"{len(keys)} keys, {len(used)} used as literals, {len(problems)} problems")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
