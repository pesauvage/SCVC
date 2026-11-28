#!/usr/bin/env python3
"""Build the D1 review page: inline the logo and tray SVGs into the template.

Usage: python3 -I design/review/build.py OUT_DIR
Writes OUT_DIR/index.html. The page also expects OUT_DIR/img/today_*.jpg
(screenshots of the current OSD), which are not in the repository.
"""

import glob
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
DESIGN = os.path.dirname(HERE)


def main():
    out_dir = sys.argv[1]
    svgs = {}
    for path in sorted(glob.glob(os.path.join(DESIGN, "logo", "*.svg")) + glob.glob(os.path.join(DESIGN, "tray", "*.svg"))):
        with open(path, encoding="utf-8") as fh:
            svgs[os.path.splitext(os.path.basename(path))[0]] = fh.read().strip()
    with open(os.path.join(HERE, "template.html"), encoding="utf-8") as fh:
        page = fh.read()
    page = page.replace("/*@SVG_DATA@*/", "const SVG = " + json.dumps(svgs, ensure_ascii=False) + ";")
    os.makedirs(out_dir, exist_ok=True)
    with open(os.path.join(out_dir, "index.html"), "w", encoding="utf-8") as fh:
        fh.write(page)
    print(f"{len(svgs)} SVG inlined, {len(page) // 1024} KiB")


if __name__ == "__main__":
    main()
