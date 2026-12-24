"""Fetch a vendor-deps release asset with optional token auth.

Used by `demos/<lib>/setup.py`, and by workflows as
`_fetch.py TAG ASSET SHA256 DST`. Single source of truth for the
download path because the token handling has security
implications: the token is only sent to `api.github.com` over
TLS, never echoed in error messages, and never persisted.

Two paths:

  * `GITHUB_TOKEN` (or `GH_TOKEN`) is set -- look the asset up
    by name on the tagged release, then `GET` its api.github.com
    asset URL with `Accept: application/octet-stream`. GitHub
    answers with a 302 to a short-lived signed CDN URL; urllib
    follows that for us. Works for private and public repos.
  * No token -- hit the public
    `https://github.com/<repo>/releases/download/<tag>/<name>`
    URL anonymously. Works once the repo is public; while the
    repo is private GitHub returns 404 to anyone unauthenticated
    (it does not distinguish 401 from 404 to avoid leaking
    repo existence).

CI sets `GITHUB_TOKEN` automatically (the per-job token); local
contributors export their own gh token only when the repo is
private.
"""

from __future__ import annotations

import hashlib
import http.client
import json
import os
import shutil
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path
from typing import Callable

REPO = "kromych/badc"


def _token() -> str | None:
    """Read the auth token from env. Never log or echo this."""
    return os.environ.get("GITHUB_TOKEN") or os.environ.get("GH_TOKEN")


def _urlopen_retry(make_request: Callable[[], object], *, attempts: int = 4):
    """Call `make_request()` (a urlopen), retrying transient failures
    with exponential backoff. The vendor-deps downloads run on every CI
    job, so an occasional GitHub 5xx / 429 or a network blip would
    otherwise turn a whole lane red. HTTP 4xx other than 429 (notably
    404, the private-repo no-token case) are not transient and raise on
    the first attempt. A connection the server closes or resets is
    transient too: urlopen raises it as http.client.HTTPException or
    OSError, not as URLError."""
    delay = 1.0
    for attempt in range(1, attempts + 1):
        try:
            return make_request()
        except urllib.error.HTTPError as e:
            if (e.code < 500 and e.code != 429) or attempt == attempts:
                raise
            sys.stderr.write(f"fetch: HTTP {e.code}, retry {attempt}/{attempts - 1}\n")
        except (http.client.HTTPException, OSError) as e:
            if attempt == attempts:
                raise
            reason = getattr(e, "reason", None) or repr(e)
            sys.stderr.write(f"fetch: {reason}, retry {attempt}/{attempts - 1}\n")
        time.sleep(delay)
        delay *= 2


def _request(url: str, *, accept: str | None = None) -> urllib.request.Request:
    """A request with optional token auth + Accept header."""
    req = urllib.request.Request(url)
    tok = _token()
    if tok:
        req.add_header("Authorization", f"token {tok}")
    if accept:
        req.add_header("Accept", accept)
    return req


def _open(url: str, *, accept: str | None = None):
    return _urlopen_retry(lambda: urllib.request.urlopen(_request(url, accept=accept)))


def _transfer(req: urllib.request.Request, dst: Path) -> None:
    """Stream the response to `req` into dst. The open and the read are
    retried together. A body cut short by a dropped connection ends the
    read without an error, so its length is checked against the header."""

    def attempt() -> None:
        with urllib.request.urlopen(req) as resp, dst.open("wb") as out:
            shutil.copyfileobj(resp, out)
            want = resp.headers.get("Content-Length")
            if want is not None and out.tell() != int(want):
                raise http.client.IncompleteRead(b"", int(want) - out.tell())

    _urlopen_retry(attempt)


def _api_asset_url(
    release_tag: str, asset_name: str, required: bool = True
) -> str | None:
    """Look up an asset's api.github.com URL by name on a tagged release.
    A missing asset exits unless `required` is off, where it is None."""
    api = f"https://api.github.com/repos/{REPO}/releases/tags/{release_tag}"
    with _open(api, accept="application/vnd.github+json") as resp:
        release = json.load(resp)
    for asset in release.get("assets", []):
        if asset["name"] == asset_name:
            return asset["url"]
    if required:
        sys.exit(f"asset {asset_name!r} not found on release {release_tag!r}")
    return None


def _download_url(url: str, dst: Path) -> None:
    _transfer(urllib.request.Request(url), dst)


def _download(
    release_tag: str, asset_name: str, dst: Path, fallback_url: str | None = None
) -> None:
    """Stream the asset bytes to dst. Picks the auth or public path
    based on whether a token is in env. An asset the release does not
    carry is fetched from `fallback_url` when one is given; the caller's
    digest check applies to those bytes all the same.
    """
    if _token():
        url = _api_asset_url(release_tag, asset_name, required=fallback_url is None)
        if url is None:
            sys.stderr.write(f"fetch: {asset_name} is not mirrored; fetching {fallback_url}\n")
            _download_url(fallback_url, dst)
            return
        req = _request(url, accept="application/octet-stream")
    else:
        req = urllib.request.Request(
            f"https://github.com/{REPO}/releases/download/{release_tag}/{asset_name}"
        )
    try:
        _transfer(req, dst)
    except urllib.error.HTTPError as e:
        if e.code == 404 and fallback_url:
            sys.stderr.write(f"fetch: {asset_name} is not mirrored; fetching {fallback_url}\n")
            _download_url(fallback_url, dst)
            return
        if e.code == 404 and not _token():
            sys.exit(
                f"download failed: HTTP 404 on {asset_name}. The badc repo is "
                "private, so anonymous GitHub release downloads return 404. "
                "Export a token with `export GITHUB_TOKEN=$(gh auth token)` "
                "and re-run."
            )
        raise


def sha256_of(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def fetch_and_verify(
    release_tag: str,
    asset_name: str,
    dst: Path,
    expected_sha256: str,
    log: Callable[[str], None] = lambda _msg: None,
    fallback_url: str | None = None,
) -> None:
    """Ensure dst contains <asset_name> from <release_tag> with the
    expected sha256. A pre-existing matching file is reused; a
    pre-existing mismatching file is deleted and refetched. On
    final hash mismatch the partial file is deleted and the
    process exits with a clear error. `fallback_url` is where the
    bytes come from while the release carries no such asset.
    """
    if dst.is_file() and sha256_of(dst) == expected_sha256:
        return
    if dst.is_file():
        log(f"stale archive at {dst}, refetching")
        dst.unlink()
    log(f"fetching {asset_name}")
    _download(release_tag, asset_name, dst, fallback_url)
    actual = sha256_of(dst)
    if actual != expected_sha256:
        dst.unlink(missing_ok=True)
        sys.exit(
            f"sha256 mismatch on {asset_name}: expected {expected_sha256}, got {actual}"
        )


def main(argv: list[str] | None = None) -> int:
    """`_fetch.py TAG ASSET SHA256 DST`: the asset at DST, its sha256 verified."""
    import argparse

    parser = argparse.ArgumentParser(description=main.__doc__)
    parser.add_argument("release_tag")
    parser.add_argument("asset")
    parser.add_argument("sha256")
    parser.add_argument("dst", type=Path)
    args = parser.parse_args(argv)
    fetch_and_verify(
        args.release_tag, args.asset, args.dst, args.sha256, lambda m: print(m, file=sys.stderr)
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
