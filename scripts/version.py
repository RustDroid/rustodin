#!/usr/bin/env python3
"""Prints the version from Cargo.toml."""

import re
from pathlib import Path

text = (Path(__file__).resolve().parent.parent / "Cargo.toml").read_text(encoding="utf-8")
print(re.search(r'^version = "([^"]+)"', text, re.M).group(1))
