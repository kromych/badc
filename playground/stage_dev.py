#!/usr/bin/env python3
"""Copy the built page to a directory as the development playground.

The copy is served from the live page's origin, which shares localStorage, so
its keys take another prefix: a fault in a branch cannot overwrite the projects
the live page saved. The page names its branch and commit and asks search
engines to leave it out.
"""

import argparse
import html
import re
import shutil
import sys
from pathlib import Path

SITE = Path(__file__).resolve().parent / "site"
LIVE_KEYS = "badc_playground_"
# Does not start with LIVE_KEYS: the live page's "Clear saved data" removes
# every key that does.
DEV_KEYS = "badc_dev_playground_"


def replace(text: str, pattern: str, new: str) -> str:
    out, n = re.subn(pattern, lambda _: new, text, flags=re.S)
    if n != 1:
        sys.exit(f"stage_dev.py: {n} matches of {pattern!r} in index.html, not 1")
    return out


def stage(dest: Path, branch: str, commit: str) -> int:
    if dest.exists():
        sys.exit(f"stage_dev.py: {dest} exists")
    shutil.copytree(SITE, dest)
    renamed = 0
    for path in sorted(dest.rglob("*.js")):
        text = path.read_text()
        renamed += text.count(LIVE_KEYS)
        path.write_text(text.replace(LIVE_KEYS, DEV_KEYS))
    if not renamed:
        sys.exit("stage_dev.py: no storage key found")
    page = dest / "index.html"
    text = page.read_text()
    label = html.escape(f"dev: {branch} @ {commit[:10]}")
    text = replace(text, r'<link rel="canonical"[^>]*>',
                   '<meta name="robots" content="noindex" />')
    text = replace(text, r'[ \t]*<meta property="og:url"[^>]*>\n', "")
    text = replace(text, r'[ \t]*<script type="application/ld\+json">.*?</script>\n', "")
    text = replace(text, r"<title>[^<]*</title>", f"<title>badc playground ({label})</title>")
    text = replace(text, r'title="badc\.dev">badc</a>',
                   f'title="badc.dev">badc</a> <span class="badge badge-muted">{label}</span>')
    page.write_text(text)
    return renamed


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("dest", type=Path)
    ap.add_argument("--branch", required=True)
    ap.add_argument("--commit", required=True)
    args = ap.parse_args()
    n = stage(args.dest, args.branch, args.commit)
    print(f"{args.dest}: {args.branch} @ {args.commit[:10]}, {n} storage keys renamed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
