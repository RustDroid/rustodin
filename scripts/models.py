#!/usr/bin/env python3
"""Rebuilds crates/rustodin-core/data/samsung-models.tsv.

The source is the list of devices that Google publishes for Google Play:
https://support.google.com/googleplay/answer/1727131

  python3 scripts/models.py              downloads the list
  python3 scripts/models.py <file.csv>   uses a copy already on disk

Only Samsung devices are kept. Rows without a model number say nothing that a
device could be recognized by, so they are left out and counted.
"""

import csv
import datetime
import re
import sys
import urllib.request
from pathlib import Path

URL = "https://storage.googleapis.com/play_public/supported_devices.csv"
OUTPUT = Path(__file__).resolve().parent.parent / "crates/rustodin-core/data/samsung-models.tsv"
# Sold under the Google brand, but made by Samsung with a Samsung number.
SAMSUNG_NUMBER = re.compile(r"(SM|GT|SGH|SCH|SPH|SHV|SHW)-[A-Z]{1,2}\d{3,4}\w*", re.I)


def clean(text):
    return " ".join(text.split())


def main():
    if len(sys.argv) > 1:
        raw = Path(sys.argv[1]).read_bytes()
    else:
        with urllib.request.urlopen(URL, timeout=60) as answer:
            raw = answer.read()
    rows = csv.reader(raw.decode("utf-16").splitlines())
    if next(rows)[:4] != ["Retail Branding", "Marketing Name", "Device", "Model"]:
        sys.exit("the list has a new layout")

    models, skipped = {}, 0
    for row in rows:
        if len(row) < 4:
            continue
        brand, name, codename, model = map(clean, row[:4])
        made_by_samsung = brand.lower() == "samsung" or (
            brand == "Google" and SAMSUNG_NUMBER.fullmatch(model)
        )
        if not made_by_samsung:
            continue
        # AT&T units put the brand in front: SAMSUNG-SM-G900A.
        model = re.sub(r"^SAMSUNG[- ](?=[A-Z]+-)", "", model, flags=re.I)
        if not model:
            skipped += 1
            continue
        spelling, names, codenames = models.setdefault(model.upper(), (set(), {}, set()))
        spelling.add(model)
        if name:
            # "Galaxy A5(2016)" and "Galaxy A5 (2016)" are one name.
            key = re.sub(r"[^a-z0-9+]", "", name.lower())
            names[key] = max(names.get(key, ""), name, key=lambda n: (len(n), n))
        if codename:
            codenames.add(codename)

    if len(models) < 3000:
        sys.exit(f"only {len(models)} models: the list looks incomplete")
    lines = [f"# Samsung devices known to Google Play, {datetime.date.today()}. Made by scripts/models.py."]
    for key in sorted(models):
        spelling, names, codenames = models[key]
        number = key if key in spelling else min(spelling)
        lines.append("\t".join([number, " / ".join(sorted(names.values())), ", ".join(sorted(codenames))]))
    OUTPUT.parent.mkdir(exist_ok=True)
    OUTPUT.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"{len(models)} models, {skipped} rows without a model number")


if __name__ == "__main__":
    main()
