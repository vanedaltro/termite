#!/usr/bin/env python3
"""Render the Homebrew formula, vcpkg port and LuaRocks rockspec for a release.

Usage:
    python3 packaging/render.py --version VERSION --archives DIR --out DIR
        [--base-url URL] [--require-all]

The templates in packaging/homebrew, packaging/vcpkg and packaging/luarocks
name the release's C library archives. This script reads the archives
(termite-VERSION-TARGET.tar.gz or .zip) from --archives, computes their
SHA-256 (Homebrew) and SHA-512 (vcpkg) checksums, and writes:

    OUT/homebrew/termite.rb
    OUT/vcpkg/termite/{vcpkg.json,portfile.cmake,usage}
    OUT/luarocks/termite-tui-PACKAGE_VERSION-1.rockspec

PACKAGE_VERSION is VERSION as Python and LuaRocks spell it: the same for a
release such as 0.7.0, and 1.0.0rc1 for the release candidate 1.0.0-rc.1.

--base-url is where the archives are downloaded from; it defaults to the
GitHub release for the version. CI renders against a local web server to
install the packages from freshly built archives. Without --require-all, a
missing archive gets an all-zero checksum and a warning, so a test can render
only the platforms it has; the release requires every archive.
"""

import argparse
import hashlib
import re
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent
REPOSITORY = "https://github.com/vanedaltro/termite"

# Every C library archive the release workflow publishes.
TARGETS = {
    "aarch64-apple-darwin": "tar.gz",
    "x86_64-apple-darwin": "tar.gz",
    "x86_64-unknown-linux-gnu": "tar.gz",
    "aarch64-unknown-linux-gnu": "tar.gz",
    "x86_64-unknown-linux-musl": "tar.gz",
    "aarch64-unknown-linux-musl": "tar.gz",
    "x86_64-pc-windows-msvc": "zip",
    "aarch64-pc-windows-msvc": "zip",
}
VERSION = re.compile(r"^(\d+\.\d+\.\d+)(?:-(alpha|beta|rc)\.(\d+))?$")
PRERELEASE = {"alpha": "a", "beta": "b", "rc": "rc"}
PLACEHOLDER = re.compile(r"@[A-Z_0-9]+(?::[a-z0-9_-]+)?@")


def archive_name(version, target):
    return f"termite-{version}-{target}.{TARGETS[target]}"


def checksums(version, archives, require_all):
    """Map each target to its (sha256, sha512) hex digests."""
    digests, missing = {}, []
    for target in TARGETS:
        path = archives / archive_name(version, target)
        if not path.is_file():
            missing.append(path.name)
            digests[target] = ("0" * 64, "0" * 128)
            continue
        sha256, sha512 = hashlib.sha256(), hashlib.sha512()
        with path.open("rb") as archive:
            for block in iter(lambda: archive.read(1 << 20), b""):
                sha256.update(block)
                sha512.update(block)
        sidecar = path.with_name(path.name + ".sha256")
        if sidecar.is_file():
            recorded = sidecar.read_text().split()[0].lower()
            if recorded != sha256.hexdigest():
                raise SystemExit(f"{sidecar.name} records {recorded}, but {path.name} hashes to {sha256.hexdigest()}")
        digests[target] = (sha256.hexdigest(), sha512.hexdigest())
    if missing:
        if require_all:
            raise SystemExit("missing release archives: " + ", ".join(missing))
        for name in missing:
            print(f"warning: {name} not found; its checksum is a placeholder", file=sys.stderr)
    return digests


def substitute(text, version, base_url, digests):
    text = text.replace("@VERSION@", version).replace("@BASE_URL@", base_url)
    for target, (sha256, sha512) in digests.items():
        text = text.replace(f"@SHA256:{target}@", sha256).replace(f"@SHA512:{target}@", sha512)
    leftover = PLACEHOLDER.findall(text)
    if leftover:
        raise SystemExit("unfilled placeholders: " + ", ".join(sorted(set(leftover))))
    return text


def package_version(version):
    """The version as Python and LuaRocks spell it: 1.0.0-rc.1 is 1.0.0rc1.

    Both reject a hyphen inside the version (LuaRocks reads the last hyphen
    as the start of the rockspec revision), so a prerelease drops the hyphen
    and the dot, as PEP 440 normalizes it. A plain X.Y.Z is unchanged.
    """
    match = VERSION.match(version)
    if not match:
        raise SystemExit(f"{version!r} is not a release version such as 0.5.0 or 1.0.0-rc.1")
    base, kind, number = match.groups()
    return base if kind is None else f"{base}{PRERELEASE[kind]}{number}"


def release_rockspec(version):
    """The scm rockspec, pinned to the release version and its tag."""
    text = (ROOT / "luarocks" / "termite-tui-scm-1.rockspec").read_text()
    rock = package_version(version)
    pinned = text.replace('version = "scm-1"', f'version = "{rock}-1"')
    pinned = pinned.replace('   branch = "main",', f'   tag = "v{version}",')
    if pinned.count(f"{rock}-1") != 1 or f'tag = "v{version}"' not in pinned:
        raise SystemExit("termite-tui-scm-1.rockspec no longer has the expected version and branch lines")
    return pinned


def render(version, archives, out, base_url=None, require_all=False):
    package_version(version)  # rejects a version the packages cannot spell
    base_url = (base_url or f"{REPOSITORY}/releases/download/v{version}").rstrip("/")
    digests = checksums(version, Path(archives), require_all)
    out = Path(out)
    written = []

    def write(path, text):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        written.append(path)

    write(out / "homebrew" / "termite.rb",
          substitute((ROOT / "homebrew" / "termite.rb").read_text(), version, base_url, digests))
    port = out / "vcpkg" / "termite"
    if port.exists():
        shutil.rmtree(port)
    for name in ("vcpkg.json", "portfile.cmake", "usage"):
        write(port / name, substitute((ROOT / "vcpkg" / "termite" / name).read_text(), version, base_url, digests))
    write(out / "luarocks" / f"termite-tui-{package_version(version)}-1.rockspec", release_rockspec(version))
    return written


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--version", required=True)
    parser.add_argument("--archives", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("--base-url")
    parser.add_argument("--require-all", action="store_true")
    args = parser.parse_args(argv)
    for path in render(args.version, args.archives, args.out, args.base_url, args.require_all):
        print(path)


if __name__ == "__main__":
    main()
