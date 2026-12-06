"""A Markdown browser on the idiomatic Python application layer.

A directory tree on the left, the document in the middle and its table of
contents on the right. Selecting a file loads it in an async worker (the
read runs in a thread, so a slow disk never blocks input), links to other
Markdown files are followed, and Back returns to the previous document.
Written fresh for `termite_tui.app`, in the spirit of Textual's Markdown and
code-browser gallery apps. Run it from the repository root:

    TERMITE_LIBRARY=target/debug/libtermite_ffi.dylib PYTHONPATH=bindings/python \
        python3 examples/python/app_markdown_browser.py [directory]

The directory defaults to `docs`. Tab moves between the panes, Enter opens a
file or a heading, Left and Right pick a link in the document, `t` and `f`
toggle the contents and the files, `b` goes back and `q` quits.
"""

from __future__ import annotations

import asyncio
import sys
from pathlib import Path
from typing import List, Optional

from termite_tui.app import App, ComposeResult, on, work
from termite_tui.widgets import (
    Footer, Header, Horizontal, ListView, MarkdownViewer, Tree, TreeNode,
)


def markdown_children(directory: Path) -> List[Path]:
    """Subdirectories, then Markdown files, each sorted by name; hidden ones skipped."""
    entries = [entry for entry in directory.iterdir() if not entry.name.startswith(".")]
    folders = sorted((entry for entry in entries if entry.is_dir()), key=lambda e: e.name)
    files = sorted((entry for entry in entries if entry.suffix == ".md"), key=lambda e: e.name)
    return folders + files


class MarkdownBrowser(App[None]):
    TITLE = "Markdown browser"
    CSS = """
    #files { width: 26; border: round $panel; border-title-color: $muted; }
    #document { width: 1fr; padding: 0 1; border: round $panel; text-wrap: wrap; }
    #toc { width: 28; border: round $panel; border-title-color: $muted; }
    #files:focus, #document:focus, #toc:focus { border: round $accent; }
    """
    BINDINGS = [
        ("t", "toggle_toc", "Contents"),
        ("f", "toggle_files", "Files"),
        ("b", "back", "Back"),
        ("q", "quit", "Quit"),
    ]

    def __init__(self, root: Path) -> None:
        super().__init__()
        self.root = root.resolve()
        self.history: List[Path] = []
        self.current: Optional[Path] = None

    def compose(self) -> ComposeResult:
        yield Header()
        with Horizontal():
            tree: Tree[Path] = Tree(self.root.name, self.root, id="files")
            tree.border_title = " Files "
            self.add_entries(tree.root)
            yield tree
            yield MarkdownViewer("Select a Markdown file.", id="document")
            toc = ListView(id="toc")
            toc.border_title = " Contents "
            yield toc
        yield Footer()

    def on_mount(self) -> None:
        self.query_one("#files").focus()

    def add_entries(self, node: TreeNode[Path]) -> None:
        """Fill a directory node with its entries (folders load when expanded)."""
        assert node.data is not None
        for entry in markdown_children(node.data):
            if entry.is_dir():
                node.add(entry.name + "/", entry)
            else:
                node.add_leaf(entry.name, entry)

    def on_tree_node_expanded(self, message: Tree.NodeExpanded) -> None:
        node = message.node
        if node.data is not None and node.data.is_dir() and not node.children:
            self.add_entries(node)

    def on_tree_node_selected(self, message: Tree.NodeSelected) -> None:
        path = message.node.data
        if path is not None and path.is_file():
            self.open(path)

    def open(self, path: Path, *, remember: bool = True) -> None:
        if remember and self.current is not None and self.current != path:
            self.history.append(self.current)
        self.current = path
        self.sub_title = f"Loading {path.name}..."
        self.load(path)

    @work(exclusive=True, group="load")
    async def load(self, path: Path) -> None:
        text = await asyncio.to_thread(path.read_text, encoding="utf-8")
        viewer = self.query_one("#document", MarkdownViewer)
        viewer.update(text)
        self.query_one("#toc", ListView).set_items(
            "  " * (level - 1) + title for level, title in viewer.headings)
        self.sub_title = path.relative_to(self.root).as_posix()

    @on(ListView.Selected, "#toc")
    def jump(self, message: ListView.Selected) -> None:
        self.query_one("#document", MarkdownViewer).scroll_to_heading(message.index)

    def on_markdown_viewer_link_clicked(self, message: MarkdownViewer.LinkClicked) -> None:
        target = message.href.split("#", 1)[0]
        if self.current is None or not target or "://" in target:
            self.notify(f"Not a local document: {message.href}", severity="warning")
            return
        path = (self.current.parent / target).resolve()
        if path.suffix == ".md" and path.is_file():
            self.open(path)
        else:
            self.notify(f"Cannot open {target}", severity="warning")

    def action_back(self) -> None:
        if self.history:
            self.open(self.history.pop(), remember=False)

    def action_toggle_toc(self) -> None:
        toc = self.query_one("#toc")
        toc.display = not toc.display

    def action_toggle_files(self) -> None:
        files = self.query_one("#files")
        files.display = not files.display


if __name__ == "__main__":
    MarkdownBrowser(Path(sys.argv[1] if len(sys.argv) > 1 else "docs")).run()
