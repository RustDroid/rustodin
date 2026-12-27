#!/usr/bin/env python3
"""Checks links, anchors, images and SVG files of the documentation.

With --external it also requests every external address, which needs a
connection and is not part of CI.
"""

import re
import sys
import unicodedata
import urllib.parse
import urllib.request
import xml.etree.ElementTree as ET
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SKIP = {"target", ".git", "node_modules"}


def slug(heading, seen):
    """The anchor that GitHub gives to a heading."""
    text = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", heading)
    text = re.sub(r"[`*]", "", text).strip().lower()
    text = "".join(
        c for c in text
        if c in "-_ " or unicodedata.category(c)[0] in "LN" or c == "\ufe0f"
    ).replace(" ", "-")
    count = seen.get(text, 0)
    seen[text] = count + 1
    return f"{text}-{count}" if count else text


def prose(text):
    """The document without code, where brackets are not links."""
    text = re.sub(r"^```.*?^```", "", text, flags=re.S | re.M)
    return re.sub(r"`[^`\n]*`", "", text)


def anchors(path):
    text = re.sub(r"^```.*?^```", "", path.read_text(encoding="utf-8"), flags=re.S | re.M)
    seen = {}
    return {slug(h, seen) for h in re.findall(r"^#{1,6} (.+)$", text, re.M)}


def links(text):
    text = prose(text)
    yield from re.findall(r"\]\(<?([^)\s>]+(?:\([^)\s]*\)[^)\s>]*)?)>?(?: \"[^\"]*\")?\)", text)
    yield from re.findall(r'(?:src|srcset|href)="([^"]+)"', text)


def request(item):
    """What is wrong with an external address, or None."""
    link, name = item
    query = urllib.request.Request(link, headers={"User-Agent": "Mozilla/5.0 link-check"})
    try:
        with urllib.request.urlopen(query, timeout=15) as reply:
            reply.read(1)
    except Exception as error:  # noqa: BLE001 - every failure is reported
        return f"{name}: {link}: {error}"
    return None


def main():
    problems = []
    external = set()
    pages = [p for p in ROOT.rglob("*.md") if not SKIP & set(p.relative_to(ROOT).parts)]
    for page in pages:
        name = page.relative_to(ROOT)
        for link in links(page.read_text(encoding="utf-8")):
            if re.match(r"https?:", link):
                external.add((link, str(name)))
                continue
            if link.startswith("mailto:"):
                problems.append(f"{name}: address in public: {link}")
                continue
            target, _, anchor = link.partition("#")
            file = (page.parent / urllib.parse.unquote(target)).resolve() if target else page
            if not file.exists():
                problems.append(f"{name}: {link} does not exist")
            elif anchor and file.suffix == ".md":
                if urllib.parse.unquote(anchor) not in anchors(file):
                    problems.append(f"{name}: {link} has no such heading")
    for file in ROOT.glob("assets/**/*.svg"):
        try:
            ET.parse(file)
        except ET.ParseError as error:
            problems.append(f"{file.relative_to(ROOT)}: {error}")

    if "--external" in sys.argv[1:]:
        with ThreadPoolExecutor(16) as pool:
            problems += filter(None, pool.map(request, sorted(external)))

    for problem in problems:
        print(problem)
    print(f"{len(pages)} pages, {len(external)} external links, {len(problems)} problems")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
