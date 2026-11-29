#!/usr/bin/env python3
"""Build the D1 review pages as self-contained local HTML files.

Usage: python3 -I design/review/build.py [OUT_DIR] [IMG_DIR]
Writes, in OUT_DIR (default: design/review/out/), with the logo and tray SVGs
inlined so that they work from file:// without network:
  - index.html from iter3.html (current iteration; iteration 2 is in git history);
  - iter1.html from iter1.html (first iteration, kept for reference).
IMG_DIR, if given, holds today_*.jpg (screenshots of the current OSD, not in
the repository), copied to OUT_DIR/img/. Open the result with
`open design/review/out/index.html`.
"""

import glob
import json
import os
import shutil
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
DESIGN = os.path.dirname(HERE)
PAGES = [("iter3.html", "index.html"), ("iter1.html", "iter1.html")]


def load_svgs():
    svgs = {}
    paths = glob.glob(os.path.join(DESIGN, "logo", "*.svg")) + glob.glob(os.path.join(DESIGN, "tray", "*.svg"))
    for path in sorted(paths):
        with open(path, encoding="utf-8") as fh:
            svgs[os.path.splitext(os.path.basename(path))[0]] = fh.read().strip()
    return svgs


def build_page(template, svgs):
    with open(os.path.join(HERE, template), encoding="utf-8") as fh:
        page = fh.read()
    page = page.replace("/*@SVG_DATA@*/", "const SVG = " + json.dumps(svgs, ensure_ascii=False) + ";")
    # The template starts with <title> and <style>: they become the head.
    head_end = page.index("</style>") + len("</style>")
    return (
        '<!doctype html>\n<html lang="fr">\n<head>\n<meta charset="utf-8">\n'
        '<meta name="viewport" content="width=device-width, initial-scale=1">\n'
        + page[:head_end]
        + "\n</head>\n<body>\n"
        + page[head_end:]
        + "\n</body>\n</html>\n"
    )


def main():
    out_dir = sys.argv[1] if len(sys.argv) > 1 else os.path.join(HERE, "out")
    img_dir = sys.argv[2] if len(sys.argv) > 2 else None
    svgs = load_svgs()
    os.makedirs(out_dir, exist_ok=True)
    if img_dir:
        os.makedirs(os.path.join(out_dir, "img"), exist_ok=True)
        for path in glob.glob(os.path.join(img_dir, "today_*.jpg")):
            shutil.copy2(path, os.path.join(out_dir, "img", os.path.basename(path)))
    for template, name in PAGES:
        page = build_page(template, svgs)
        with open(os.path.join(out_dir, name), "w", encoding="utf-8") as fh:
            fh.write(page)
        print(f"{name}: {len(svgs)} SVG inlined, {len(page) // 1024} KiB")


if __name__ == "__main__":
    main()
