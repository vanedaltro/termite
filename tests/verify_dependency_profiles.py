"""Verify the Cargo dependency boundary for every declared release profile."""

import json
from pathlib import Path
import re
import subprocess


ROOT = Path(__file__).resolve().parents[1]
BACKENDS = ("termina", "termion", "termwiz")
# The optional Ratatui adapter: a workspace of its own that no profile may reach.
COMPAT = "termite-ratatui-compat"
COMPAT_DIR = ROOT / "crates" / COMPAT


def cargo(*args):
    return subprocess.check_output(["cargo", *args], cwd=ROOT, text=True)


def reject_ratatui(names, source):
    forbidden = sorted(
        name for name in set(names)
        if name == "ratatui" or name.startswith("ratatui-") or name == COMPAT
    )
    if forbidden:
        raise SystemExit(f"{source} includes {', '.join(forbidden)}")


def verify_tree(profile, args, required):
    graph = cargo(
        "tree", "--locked", "--prefix", "none", "--format", "{p} | {f}", *args
    )
    packages = {}
    for line in graph.splitlines():
        if not line.strip():
            continue
        package, features = line.split(" | ", 1)
        name = package.split()[0]
        resolved_features = features.removesuffix(" (*)").strip().split(",")
        packages.setdefault(name, set()).update(resolved_features)
    reject_ratatui(packages, profile)
    missing = set(required) - packages.keys()
    if missing:
        raise SystemExit(f"{profile} is missing {', '.join(sorted(missing))}")
    print(f"{profile}: checked {len(packages)} packages")
    return packages


def verify_compat_boundary(manifest):
    """The Ratatui adapter stays outside the workspace, its lockfile and publishing."""
    members = {package["name"] for package in manifest["packages"]}
    if COMPAT in members:
        raise SystemExit(f"{COMPAT} must not be a member of the Termite workspace")
    workspace = (ROOT / "Cargo.toml").read_text()
    exclude = re.search(r"^exclude\s*=\s*\[([^\]]*)\]", workspace, re.MULTILINE)
    excluded = re.findall(r'"([^"]+)"', exclude.group(1)) if exclude else []
    if f"crates/{COMPAT}" not in excluded:
        raise SystemExit(f"Cargo.toml must exclude crates/{COMPAT} from the workspace")
    compat = (COMPAT_DIR / "Cargo.toml").read_text()
    if not re.search(r"^publish = false$", compat, re.MULTILINE):
        raise SystemExit(f"{COMPAT} must set publish = false")
    if not re.search(r"^\[workspace\]$", compat, re.MULTILINE):
        raise SystemExit(f"{COMPAT} must be a workspace of its own")
    # The adapter's own lockfile is where Ratatui is allowed, and must be.
    locked = re.findall(r'^name = "([^"]+)"$', (COMPAT_DIR / "Cargo.lock").read_text(), re.MULTILINE)
    if "ratatui-core" not in locked or "termite-tui" not in locked:
        raise SystemExit(f"{COMPAT}/Cargo.lock should resolve ratatui-core and termite-tui")
    print(f"{COMPAT}: outside the workspace, unpublished, with its own Ratatui lockfile")


def main():
    manifest = json.loads(cargo("metadata", "--locked", "--no-deps", "--format-version", "1"))
    verify_compat_boundary(manifest)
    for package in manifest["packages"]:
        reject_ratatui(
            (dependency["name"] for dependency in package["dependencies"]),
            package["manifest_path"],
        )
    names = re.findall(r'^name = "([^"]+)"$', (ROOT / "Cargo.lock").read_text(), re.MULTILINE)
    if not names:
        raise SystemExit("Cargo.lock has no package names")
    reject_ratatui(names, "Cargo.lock")
    print("Workspace manifests and Cargo.lock: no Ratatui declarations or packages")

    for package in ("termite-tui", "termite-tui-ffi"):
        verify_tree(
            f"{package} default",
            ("-p", package, "--target", "all"),
            (package, "crossterm", "termite-render"),
        )
        for backend in BACKENDS:
            verify_tree(
                f"{package} with {backend}",
                ("-p", package, "--target", "all", "--features", f"backend-{backend}"),
                (package, backend, "termite-render"),
            )
    for package in ("termite-tui", "termite-tui-ffi"):
        default = verify_tree(
            f"{package} without syntax",
            ("-p", package, "--target", "all", "-e", "normal,build"),
            (package, "termite-render"),
        )
        if any(name.startswith("tree-sitter") for name in default):
            raise SystemExit(f"{package} resolves Tree-sitter without the syntax feature")
        verify_tree(
            f"{package} with syntax",
            ("-p", package, "--target", "all", "--features", "syntax"),
            (package, "tree-sitter", "tree-sitter-json", "tree-sitter-python", "termite-render"),
        )
    verify_tree(
        "Browser runtime",
        ("-p", "termite-tui", "--target", "all", "--features", "browser"),
        ("termite-tui", "tiny_http", "termite-render"),
    )
    wasm = verify_tree(
        "WebAssembly demos",
        ("-p", "termite-web", "--target", "wasm32-unknown-unknown", "-e", "normal,build"),
        ("termite-web", "termite-tui", "termite-render"),
    )
    terminal = wasm.keys() & {"crossterm", "libc", "tiny_http", "getrandom", *BACKENDS}
    if terminal:
        raise SystemExit(f"WebAssembly demos resolve terminal or server crates: {', '.join(sorted(terminal))}")
    embedded = verify_tree(
        "Alloc-only renderer",
        ("-p", "termite-embedded-example", "--target", "thumbv7em-none-eabihf"),
        ("termite-embedded-example", "termite-render", "serde"),
    )
    hosted = embedded.keys() & {"termite-tui", "termite-tui-ffi", "crossterm", "tiny_http",
                                "tree-sitter", *BACKENDS}
    if hosted or "std" in embedded["serde"] or "std" in embedded.get("serde_core", ()):
        raise SystemExit("Alloc-only renderer resolves a hosted runtime or Serde std")
    verify_tree(
        "Workspace with all features",
        ("--workspace", "--all-features", "--target", "all"),
        ("termite-tui", "termite-tui-ffi", "termite-embedded-example", "tiny_http", *BACKENDS),
    )


if __name__ == "__main__":
    main()
