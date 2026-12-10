"""Check that the documentation names things that exist.

Scans README.md, CONTRIBUTING.md, GOVERNANCE.md, SECURITY.md, docs/*.md and
site/pages/*.html and fails
when one of them mentions:

- a `just` recipe the justfile does not define;
- a `TERMITE_*` environment variable or constant that no source file uses;
- a repository path (in backticks, or as a relative or GitHub link) that does
  not exist, or a Markdown link whose `#anchor` has no heading in its target;
- a `cargo run ... --example NAME` or `-p PACKAGE` that Cargo would not find;
- an ABI minor version newer than the library's, or a "current" ABI that is
  not the library's;
- a named document feature, in the protocol page's feature table, that
  differs from `NAMED_FEATURES` in crates/termite/src/document.rs;
- an ABI minor after 1.63 (the last capability mask bit) that a page names
  but that no `NAMED_FEATURES` entry gives as its first minor, so every
  feature added without a mask bit is discoverable by name (decision D-11);
- a `TERMITE_ABI_MAJOR` or `TERMITE_ABI_MINOR` macro in termite.h that
  differs from the library's ABI version;
- a scene protocol operation (a `Request` variant in
  crates/termite/src/document.rs) that no page in docs/ names, as `` `op` ``
  or `"op":"op"`, so every operation a fixture can freeze is documented;
- a release-to-ABI table in docs/stability.md whose row for the workspace
  version is not the library's ABI minor, whose minors go down, or (when
  the release tags are present) whose released row differs from its tag.

Paths that are generated, belong to another project or hold a placeholder
are skipped (see SKIP_PATHS and PLACEHOLDER). The checks only read files, so
they run in a second.

Usage: python3 tests/verify_docs.py [repository root]
"""

from pathlib import Path
import html
import re
import subprocess
import sys

# Top-level entries a backticked path may start with to count as a
# repository path.
TOP_LEVEL = ("benchmarks", "bindings", "cookbook", "crates", "docs", "examples", "fuzz", "openspec",
             "packaging", "site", "templates", "tests", ".github")

# Mentioned paths that are not in the repository on purpose: generated
# files and directories, example output and other projects' files.
SKIP_PREFIXES = ("fuzz/corpus", "fuzz/artifacts", "crates/termite/tests/snapshots/status_label")
SKIP_PATHS = {
    # Files in Textual's repository, compared with Termite's apps.
    "docs/examples/tutorial/stopwatch.py",
    "docs/examples/themes/todo_app.py",
    "examples/markdown.py",
    "examples/code_browser.py",
}

# A path holding one of these is a pattern, not a file.
PLACEHOLDER = re.compile(r"VERSION|NAME|X\.Y|\*|<|\{|\.\.\.|TARGET")

# Directories a path in a guide may be relative to, besides the root: the
# crate a Rust guide talks about and the Go module a Go guide runs from.
# The cookbook guide also names files inside each starter (such as
# `tests/app.rs`), so every starter directory is added as a base at run time.
BASES = ("", "crates/termite/", "bindings/go/", "bindings/python/")

# Names that start with TERMITE_ but are prefixes or prose, not identifiers.
ENV_PREFIXES = {"TERMITE_CAP_"}

GITHUB = re.compile(r"https://github\.com/vanedaltro/termite/(?:blob|tree)/main/([^)\s\"'#>]+)(#[^)\s\"'>]*)?")


def documents(root):
    files = [root / "README.md", root / "CONTRIBUTING.md", root / "GOVERNANCE.md", root / "SECURITY.md"]
    files += sorted((root / "docs").glob("*.md"))
    files += sorted((root / "site/pages").glob("*.html"))
    return files


def recipes(root):
    names = set()
    for line in (root / "justfile").read_text(encoding="utf-8").splitlines():
        match = re.match(r"^@?([A-Za-z_][\w-]*)\b(?!\s*:=)[^#\n]*?:(?!=)", line)
        if match and not line.startswith(("set ", "export ", "alias ")):
            names.add(match.group(1))
    return names


def source_identifiers(root):
    """Every TERMITE_* word in the source tree outside the documentation."""
    found = set()
    for directory in ("crates", "bindings", "examples", "packaging", "tests", "site", ".github",
                      "templates", "fuzz", "benchmarks"):
        for path in (root / directory).rglob("*"):
            if path.is_file() and path.suffix not in {".png", ".snap", ".wasm"} \
                    and "target" not in path.parts and "node_modules" not in path.parts:
                try:
                    found.update(re.findall(r"TERMITE_[A-Z0-9_]+", path.read_text(encoding="utf-8")))
                except (UnicodeDecodeError, OSError):
                    pass
    found.update(re.findall(r"TERMITE_[A-Z0-9_]+", (root / "justfile").read_text(encoding="utf-8")))
    return found


def packages_and_examples(root):
    packages, examples = set(), set()
    for manifest in [root / "Cargo.toml", *root.glob("crates/*/Cargo.toml"),
                     *root.glob("crates/*/*/Cargo.toml"), *root.glob("examples/*/Cargo.toml")]:
        text = manifest.read_text(encoding="utf-8")
        match = re.search(r'^\[package\][^\[]*?^name\s*=\s*"([^"]+)"', text, re.MULTILINE | re.DOTALL)
        if match:
            packages.add(match.group(1))
        examples.update(re.findall(r'^\[\[example\]\]\s*\nname\s*=\s*"([^"]+)"', text, re.MULTILINE))
        crate = manifest.parent
        examples.update(path.stem for path in crate.glob("examples/*.rs"))
        examples.update(path.parent.name for path in crate.glob("examples/*/main.rs"))
    return packages, examples


def abi_minor(root):
    source = (root / "crates/termite-ffi/src/lib.rs").read_text(encoding="utf-8")
    match = re.search(r"fn termite_abi_version\(\) -> u32 \{\s*\(1 << 16\) \| (\d+)", source)
    if not match:
        raise SystemExit("crates/termite-ffi/src/lib.rs: termite_abi_version not found")
    return int(match.group(1))


def slug(text):
    text = re.sub(r"<[^>]+>", "", text)
    text = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", text).lower()
    text = re.sub(r"[^\w\- ]", "", text)
    return text.strip().replace(" ", "-")


def anchors(path, cache={}):
    if path not in cache:
        ids, seen, fence = set(), {}, False
        for line in path.read_text(encoding="utf-8").splitlines():
            if line.startswith("```"):
                fence = not fence
            match = re.match(r"^#{1,6}\s+(.*?)\s*#*$", line)
            if match and not fence:
                base = slug(match.group(1))
                count = seen.get(base, 0)
                seen[base] = count + 1
                ids.add(base if count == 0 else f"{base}-{count}")
        cache[path] = ids
    return cache[path]


def code_spans(text, is_html):
    """Inline code and code blocks, as plain text."""
    if is_html:
        spans = re.findall(r"<code[^>]*>(.*?)</code>", text, re.DOTALL)
        return [html.unescape(re.sub(r"<[^>]+>", "", span)) for span in spans]
    blocks = re.findall(r"^```[^\n]*\n(.*?)^```", text, re.MULTILINE | re.DOTALL)
    prose = re.sub(r"^```[^\n]*\n.*?^```", "", text, flags=re.MULTILINE | re.DOTALL)
    return blocks + re.findall(r"`([^`\n]+)`", prose)


def check(root):
    failures = []
    known_recipes = recipes(root)
    identifiers = source_identifiers(root)
    packages, examples = packages_and_examples(root)
    minor = abi_minor(root)
    mentioned = {}

    bases = list(BASES) + sorted(
        starter.relative_to(root).as_posix() + "/"
        for starter in root.glob("cookbook/*/*") if starter.is_dir())

    def exists(path):
        path = path.rstrip("/").rstrip(".,:;")
        return any((root / base / path).exists() for base in bases)

    for document in documents(root):
        name = document.relative_to(root).as_posix()
        text = document.read_text(encoding="utf-8")
        is_html = document.suffix == ".html"

        def fail(message, offset):
            line = text.count("\n", 0, offset) + 1
            failures.append(f"{name}:{line}: {message}")

        spans = code_spans(text, is_html)
        code = "\n".join(spans)

        for match in re.finditer(r"(?:^|[$(;&|]\s*|`)just[ \t]+([a-z][\w-]*)", code, re.MULTILINE):
            if match.group(1) not in known_recipes:
                fail(f"`just {match.group(1)}`: no such recipe", text.find(f"just {match.group(1)}"))

        for match in re.finditer(r"\bTERMITE_[A-Z0-9_]+", text):
            word = match.group(0)
            if word not in ENV_PREFIXES and word not in identifiers:
                fail(f"{word} does not appear in any source file", match.start())

        for span in spans:
            for match in re.finditer(r"(?<![\w./-])((?:%s)/[\w./+-]*)" % "|".join(map(re.escape, TOP_LEVEL)), span):
                path = match.group(1)
                if PLACEHOLDER.search(path) or path in SKIP_PATHS or path.startswith(SKIP_PREFIXES) \
                        or "/target/" in f"/{path}":
                    continue
                if not exists(path):
                    fail(f"`{path}` does not exist", text.find(path))
            for match in re.finditer(r"--example\s+([\w-]+)", span):
                if match.group(1) not in examples and not PLACEHOLDER.search(match.group(1)):
                    fail(f"--example {match.group(1)}: no such example", text.find(match.group(0)))
            for match in re.finditer(r"(?:^|\s)(?:-p|--package)\s+([\w-]+)", span):
                if match.group(1) not in packages:
                    fail(f"-p {match.group(1)}: no such package", text.find(match.group(0)))

        if is_html:
            links = []
        else:
            links = [(m.group(1), m.start()) for m in re.finditer(r"\]\(([^)\s]+)\)", text)]
        for target, offset in links:
            if re.match(r"^[a-z]+:", target):
                continue
            path, _, fragment = target.partition("#")
            resolved = (document.parent / path).resolve() if path else document
            if not resolved.exists():
                fail(f"link to a missing file: {target}", offset)
            elif fragment and resolved.suffix == ".md" and fragment not in anchors(resolved):
                fail(f"link to a missing heading: {target}", offset)

        for match in GITHUB.finditer(text):
            path = match.group(1).rstrip("/")
            if not (root / path).exists():
                fail(f"GitHub link to a missing path: {path}", match.start())

        for match in re.finditer(r"\bABI (?:version )?1\.(\d+)", text):
            line = text.count("\n", 0, match.start()) + 1
            mentioned.setdefault(int(match.group(1)), f"{name}:{line}")
            if int(match.group(1)) > minor:
                fail(f"ABI 1.{match.group(1)} is newer than the library's ABI 1.{minor}", match.start())
        for match in re.finditer(r"current library reports \*\*ABI 1\.(\d+)\*\*", text):
            if int(match.group(1)) != minor:
                fail(f"states ABI 1.{match.group(1)} as current; the library reports ABI 1.{minor}",
                     match.start())
    failures += check_feature_table(root)
    failures += check_minor_names(root, mentioned)
    failures += check_header_version(root, minor)
    failures += check_release_table(root, minor)
    failures += check_request_names(root)
    return failures


# The last ABI minor that assigned a capability mask bit. Later features are
# discoverable only through the `feature_capabilities` names.
LAST_MASK_MINOR = 63

# ABI minors after the mask that add no feature to name, with the reason.
UNNAMED_MINORS = {
    100: "added the feature_capabilities operation itself",
}


def named_features(root):
    """NAMED_FEATURES as {name: first minor}, or None when it is missing."""
    source = (root / "crates/termite/src/document.rs").read_text(encoding="utf-8")
    block = re.search(r"pub const NAMED_FEATURES: (?:\[\(&str, u16\); \d+\]|&\[\(&str, u16\)\]) = &?\[(.*?)\];",
                      source, re.DOTALL)
    if not block:
        return None
    return {name: int(minor) for name, minor in re.findall(r'\("([a-z0-9_]+)", (\d+)\)', block.group(1))}


def check_minor_names(root, mentioned):
    """Every ABI minor after the mask that a page names has a feature name."""
    code = named_features(root)
    if code is None:
        return []
    named = set(code.values())
    failures = []
    for minor, place in sorted(mentioned.items()):
        if minor > LAST_MASK_MINOR and minor not in named and minor not in UNNAMED_MINORS:
            failures.append(f"{place}: ABI 1.{minor} has no NAMED_FEATURES entry; name its feature "
                            "in crates/termite/src/document.rs and the protocol page's table")
    return failures


def check_header_version(root, minor):
    """termite.h's version macros match termite_abi_version."""
    header = (root / "crates/termite-ffi/include/termite.h").read_text(encoding="utf-8")
    found = dict(re.findall(r"^#define TERMITE_ABI_(MAJOR|MINOR) (\d+)$", header, re.MULTILINE))
    expected = {"MAJOR": "1", "MINOR": str(minor)}
    if found != expected:
        return [f"crates/termite-ffi/include/termite.h: TERMITE_ABI_MAJOR/MINOR are {found}, "
                f"but the library reports ABI 1.{minor}"]
    return []


def tagged_minor(root, version):
    """The ABI minor of release tag vVERSION, or None when the tag is not here."""
    try:
        result = subprocess.run(["git", "show", f"v{version}:crates/termite-ffi/src/lib.rs"], cwd=root,
                                capture_output=True, text=True, check=False)
    except OSError:
        return None
    match = re.search(r"fn termite_abi_version\(\) -> u32 \{\s*(?:\(1 << 16\) \| (\d+)|1 << 16)",
                      result.stdout) if result.returncode == 0 else None
    if not match:
        return None
    return int(match.group(1) or 0)


def check_release_table(root, minor):
    """docs/stability.md's release-to-ABI table names the right minors."""
    page = (root / "docs/stability.md").read_text(encoding="utf-8")
    start = page.find("**Release-to-ABI table.**")
    if start < 0:
        return ["docs/stability.md: no release-to-ABI table"]
    end = page.find("\n\n", page.find("| --- |", start))
    rows = re.findall(r"^\| (.+?) \| 1\.(\d+) \|$", page[start:end], re.MULTILINE)
    manifest = (root / "crates/termite/Cargo.toml").read_text(encoding="utf-8")
    version = re.search(r'^version = "([^"]+)"', manifest, re.MULTILINE).group(1)
    failures, previous, current = [], 0, None
    for cell, row_minor in rows:
        row_minor = int(row_minor)
        versions = re.findall(r"`([0-9][^`]*)`", cell)
        if row_minor < previous:
            failures.append(f"docs/stability.md: the release-to-ABI table goes down to 1.{row_minor} at {cell}")
        previous = row_minor
        for row_version in versions:
            if row_version == version:
                current = row_minor
            elif "unreleased" not in cell:
                tagged = tagged_minor(root, row_version)
                if tagged is not None and tagged != row_minor:
                    failures.append(f"docs/stability.md: the release-to-ABI table gives {row_version} "
                                    f"ABI 1.{row_minor}, but tag v{row_version} has ABI 1.{tagged}")
    if current is None:
        failures.append(f"docs/stability.md: the release-to-ABI table has no row for {version}")
    elif current != minor:
        failures.append(f"docs/stability.md: the release-to-ABI table gives {version} ABI 1.{current}, "
                        f"but the library reports ABI 1.{minor}")
    return failures


def request_names(root):
    """The `op` names of the scene protocol's Request enum."""
    source = (root / "crates/termite/src/document.rs").read_text(encoding="utf-8")
    start = source.find("enum Request {")
    if start < 0:
        return None
    names, depth = [], 0
    for line in source[start:].splitlines()[1:]:
        stripped = line.strip()
        if depth == 0:
            if stripped.startswith("}"):
                break
            match = re.match(r"([A-Z]\w*)\b", stripped)
            if match:
                names.append(re.sub(r"(?<!^)(?=[A-Z])", "_", match.group(1)).lower())
        depth += line.count("{") + line.count("(") - line.count("}") - line.count(")")
    return names


def check_request_names(root):
    """Every protocol operation is named somewhere in docs/."""
    names = request_names(root)
    if not names:
        return ["crates/termite/src/document.rs: enum Request not found"]
    pages = "\n".join(path.read_text(encoding="utf-8") for path in sorted((root / "docs").glob("*.md")))
    return [f"crates/termite/src/document.rs: the `{name}` operation is not named in any docs/*.md page"
            for name in names
            if f"`{name}`" not in pages and not re.search(r'"op":\s*"%s"' % name, pages)]


def check_feature_table(root):
    """The protocol page's named-feature table matches NAMED_FEATURES."""
    code = named_features(root)
    if code is None:
        return ["crates/termite/src/document.rs: NAMED_FEATURES not found"]
    page = (root / "docs/dashboard-protocol.md").read_text(encoding="utf-8")
    start = page.find("## Discover document features")
    end = page.find("\n## ", start + 1)
    if start < 0:
        return ["docs/dashboard-protocol.md: no 'Discover document features' section"]
    table = {name: int(minor) for name, minor in
             re.findall(r"^\| `([a-z0-9_]+)` \| 1\.(\d+) \|", page[start:end], re.MULTILINE)}
    if table == code:
        return []
    return [f"docs/dashboard-protocol.md: the feature table lists {sorted(table.items())}, "
            f"but NAMED_FEATURES has {sorted(code.items())}"]


def main():
    root = Path(sys.argv[1] if len(sys.argv) > 1 else Path(__file__).resolve().parent.parent)
    failures = check(root)
    for failure in failures:
        print(failure, file=sys.stderr)
    if failures:
        print(f"{len(failures)} documentation problem(s)", file=sys.stderr)
        return 1
    print(f"documentation references check out ({len(documents(root))} files)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
