"""Rebase local Markdown links after OpenSpec moves an active change."""

import argparse
import os
from pathlib import Path
import re
import subprocess


LINK = re.compile(r"(\]\()((?![A-Za-z][A-Za-z0-9+.-]*:|/)[^\s)#]+)(#[^\s)]*)?(?=\))")


def git(*args):
    return subprocess.check_output(["git", *args]).decode()


def rebase_links(revision, archived):
    match = re.fullmatch(r"\d{4}-\d{2}-\d{2}-(.+)", archived.name)
    if not match or archived.parent != Path("openspec/changes/archive") or not archived.is_dir():
        raise ValueError("expected an archived change under openspec/changes/archive")
    active = archived.parent.parent / match[1]
    if active.exists():
        raise ValueError(f"archive the active change first: {active}")

    def relocate(path):
        return archived / path.relative_to(active) if path.is_relative_to(active) else path

    pending = {}
    for filename in git("ls-tree", "-r", "-z", "--name-only", revision).split("\0"):
        if not filename.endswith(".md"):
            continue
        source = Path(filename)
        destination = relocate(source)
        original = git("show", f"{revision}:{filename}")

        def rebase(link):
            target = Path(os.path.normpath(source.parent / link[2]))
            relocated = relocate(target)
            if source == destination and target == relocated:
                return link[0]
            if not relocated.exists():
                raise ValueError(f"{destination}: missing link target {relocated}")
            relative = os.path.relpath(relocated, destination.parent)
            return link[1] + relative + (link[3] or "")

        updated = LINK.sub(rebase, original)
        if updated == original:
            continue
        current = destination.read_text()
        if current == original:
            pending[destination] = updated
        elif current != updated:
            raise ValueError(f"{destination} changed since {revision}; rebase its links manually")

    for destination, contents in pending.items():
        destination.write_text(contents)
    return len(pending)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("revision", help="commit containing the final active change")
    parser.add_argument("archive", type=Path, help="repository-relative archived change directory")
    args = parser.parse_args()
    try:
        print(f"Rebased links in {rebase_links(args.revision, args.archive)} Markdown files")
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"{error}\n")
