"""Collect the Python, Go, C and C++ API references for the website.

Everything here reads the repository at build time; nothing is committed or
downloaded. site/build.py renders what these functions return.

* Python: imports termite_tui from bindings/python (importing does not load
  the native library) and reads each public object with inspect. Signatures
  show the annotations as written in the source.
* Go: runs site/godoc (a small go/doc program, standard library only) on the
  packages of bindings/go and reads its JSON.
* C and C++: a small parser for the headers' declarations and the comments
  directly above them. It groups functions, types, constant enums and
  #define bit sets, and skips function bodies, private class members and
  `detail` namespaces.

Each language yields a list of Module objects; each module holds Items with
a kind, a name, a unique anchor, declaration code, a doc comment in the
language's own format and nested child items.
"""

from __future__ import annotations

import enum
import importlib
import inspect
import json
import os
import re
import shutil
import subprocess
import sys
import typing
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Dict, Iterator, List, Optional, Tuple

ROOT = Path(__file__).resolve().parent.parent


class ApiReferenceError(Exception):
    """A reference could not be generated."""


@dataclass
class Item:
    kind: str           # class, function, method, property, attribute, constant, type, struct, enum, macro, ...
    name: str           # display name, such as "Session.poll"
    anchor: str         # unique HTML id on the module page
    code: str = ""      # declaration or signature
    doc: str = ""       # doc comment in the module's doc format
    source: str = ""    # repository path
    line: int = 0
    children: List["Item"] = field(default_factory=list)
    documented: bool = True  # False when the item could carry a doc comment and has none
    rows: List[Tuple[str, str, str]] = field(default_factory=list)  # (name, value, doc) for constant groups


@dataclass
class Module:
    lang: str           # python, go, c, cpp
    slug: str           # output file stem under api/<lang>/
    title: str          # module, package or header name
    summary: str        # one line for index cards and the search index
    doc: str            # module doc in the doc format
    doc_format: str     # rst, go or c
    code_lang: str      # highlighter language for declarations
    source: str         # repository path for the "Source" link
    usage: str = ""     # import or include line
    items: List[Item] = field(default_factory=list)

    def walk(self) -> Iterator[Item]:
        stack = list(reversed(self.items))
        while stack:
            item = stack.pop()
            yield item
            stack.extend(reversed(item.children))


def first_sentence(text: str, limit: int = 160) -> str:
    text = re.sub(r"\s+", " ", text or "").strip()
    match = re.match(r"(.+?[.!?])(?:\s|$)", text)
    sentence = match.group(1) if match else text
    sentence = re.sub(r":(?:class|meth|func|mod|attr|data|exc|obj):`~?([^`]+)`", r"\1", sentence)
    sentence = sentence.replace("``", "").replace("`", "")
    return sentence if len(sentence) <= limit else sentence[:limit - 1].rstrip() + "…"


class Anchors:
    """Unique HTML ids for one page."""

    def __init__(self) -> None:
        self.used: set = set()

    def __call__(self, name: str) -> str:
        base = re.sub(r"[^A-Za-z0-9_.:-]+", "-", name).strip("-") or "item"
        anchor, count = base, 2
        while anchor in self.used:
            anchor = f"{base}-{count}"
            count += 1
        self.used.add(anchor)
        return anchor


# ─── Python ────────────────────────────────────────────────────────────────

# Module, file stem and the names to document (None: the public names the
# module defines itself).
PYTHON_MODULES = [
    ("termite_tui", "termite_tui", "bindings/python/termite_tui/__init__.py"),
    ("termite_tui.app", "termite_tui.app", "bindings/python/termite_tui/app/__init__.py"),
    ("termite_tui.widgets", "termite_tui.widgets", "bindings/python/termite_tui/widgets/__init__.py"),
    ("termite_tui.testing", "termite_tui.testing", "bindings/python/termite_tui/testing.py"),
    ("termite_tui.authoring", "termite_tui.authoring", "bindings/python/termite_tui/authoring.py"),
    ("termite_tui.capture", "termite_tui.capture", "bindings/python/termite_tui/capture.py"),
]
# Constants of the low-level module, grouped by prefix.
PYTHON_CONSTANT_GROUPS = [
    ("CAP_", "Capability bits", "Bits of :meth:`Session.capabilities`, one per ABI 1 feature. "
     "Each matches the C macro ``TERMITE_`` plus the same name."),
    ("LOOP_", "Event-loop features", "Bits of :func:`event_loop_features`."),
    ("STATUS_", "Status codes", "Values of :attr:`TermiteError.status` that callers may want to test."),
]


def _clean_annotation(annotation: Any) -> str:
    if isinstance(annotation, typing.ForwardRef):
        annotation = annotation.__forward_arg__
    if isinstance(annotation, str):
        text = annotation
    else:
        text = inspect.formatannotation(annotation)
    text = re.sub(r"\btyping(?:_extensions)?\.", "", text)
    text = re.sub(r"\b(?:termite_tui|collections\.abc|asyncio\.(?=[a-z]))(?:\.\w+)*\.(?=\w+)",
                  "", text) if "termite_tui" in text else text
    text = re.sub(r"\bNoneType\b", "None", text)
    # Forward references written as strings inside an annotation.
    return re.sub(r"'([\w.]+(?:\[[\w., \[\]]*\])?)'", r"\1", text)


def _alias_text(value: Any) -> str:
    """A type alias as written: ``Literal['a', 'b']``, ``Dict[str, Any]``, ``Callable[..., Any]``."""
    if value is Ellipsis:
        return "..."
    if value is type(None):
        return "None"
    if isinstance(value, typing.ForwardRef):
        return value.__forward_arg__
    if isinstance(value, list):
        return "[" + ", ".join(_alias_text(item) for item in value) + "]"
    origin, args = typing.get_origin(value), typing.get_args(value)
    if origin is None or not args:
        return _clean_annotation(value)
    if origin is typing.Literal:
        return "Literal[" + ", ".join(repr(arg) for arg in args) + "]"
    name = getattr(value, "_name", None) or getattr(origin, "__name__", str(origin))
    return f"{name}[{', '.join(_alias_text(arg) for arg in args)}]"


def _default(value: Any) -> str:
    if isinstance(value, enum.Enum):
        return f"{type(value).__name__}.{value.name}"
    if inspect.isclass(value) or inspect.isfunction(value):
        return value.__name__
    text = repr(value)
    return text if len(text) <= 60 else "…"


def python_signature(obj: Any, name: str, drop_first: bool) -> str:
    try:
        signature = inspect.signature(obj)
    except (TypeError, ValueError):
        return f"{name}(…)"
    params = list(signature.parameters.values())
    if drop_first and params and params[0].name in ("self", "cls"):
        params = params[1:]
    parts: List[str] = []
    seen_kw_only = False
    for index, param in enumerate(params):
        if param.kind is param.KEYWORD_ONLY and not seen_kw_only:
            parts.append("*")
            seen_kw_only = True
        prefix = {param.VAR_POSITIONAL: "*", param.VAR_KEYWORD: "**"}.get(param.kind, "")
        if param.kind is param.VAR_POSITIONAL:
            seen_kw_only = True
        text = prefix + param.name
        if param.annotation is not param.empty:
            text += f": {_clean_annotation(param.annotation)}"
            if param.default is not param.empty:
                text += f" = {_default(param.default)}"
        elif param.default is not param.empty:
            text += f"={_default(param.default)}"
        parts.append(text)
        if param.kind is param.POSITIONAL_ONLY and (index + 1 == len(params)
                                                    or params[index + 1].kind is not param.POSITIONAL_ONLY):
            parts.append("/")
    result = ""
    if signature.return_annotation is not signature.empty:
        result = f" -> {_clean_annotation(signature.return_annotation)}"
    single = f"{name}({', '.join(parts)}){result}"
    if len(single) <= 88:
        return single
    return f"{name}(\n" + "".join(f"    {part},\n" for part in parts) + f"){result}"


def _source_of(obj: Any) -> Tuple[str, int]:
    try:
        target = inspect.unwrap(obj)
        path = inspect.getsourcefile(target)
        line = inspect.getsourcelines(target)[1]
    except (TypeError, OSError):
        return "", 0
    if not path:
        return "", 0
    try:
        return Path(path).resolve().relative_to(ROOT).as_posix(), line
    except ValueError:
        return "", 0


def _own_doc(obj: Any) -> str:
    """The docstring written on obj itself, not one inherited from a base."""
    doc = obj.__dict__.get("__doc__") if inspect.isclass(obj) else getattr(obj, "__doc__", None)
    if inspect.isclass(obj) and doc and issubclass(obj, enum.Enum) and doc == "An enumeration.":
        return ""
    if inspect.isclass(obj) and obj.__module__.startswith("termite_tui") and doc:
        # Dataclasses synthesise a docstring from the signature.
        if re.fullmatch(rf"{re.escape(obj.__name__)}\(.*\)", doc.strip(), re.DOTALL):
            return ""
    return inspect.cleandoc(doc) if doc else ""


def _inherited_doc(cls: type, name: str) -> str:
    """The docstring of the member an override replaces, as inspect.getdoc finds it."""
    for base in cls.__mro__[1:]:
        member = base.__dict__.get(name)
        if member is None:
            continue
        if isinstance(member, (staticmethod, classmethod)):
            member = member.__func__
        doc = getattr(member, "__doc__", None)
        if doc and (inspect.isfunction(member) or isinstance(member, property)):
            return inspect.cleandoc(doc)
    return ""


class PythonReference:
    def __init__(self) -> None:
        path = str(ROOT / "bindings/python")
        if path not in sys.path:
            sys.path.insert(0, path)
        self.modules: List[Module] = []

    def build(self) -> List[Module]:
        for name, slug, source in PYTHON_MODULES:
            try:
                module = importlib.import_module(name)
            except ImportError as error:
                raise ApiReferenceError(f"cannot import {name} from bindings/python: {error}") from error
            loaded = getattr(module, "__file__", "") or ""
            if not Path(loaded).resolve().is_relative_to((ROOT / "bindings/python").resolve()):
                raise ApiReferenceError(f"{name} was imported from {loaded}, not from bindings/python")
            self.modules.append(self.module(module, slug, source))
        return self.modules

    def public_names(self, module: Any) -> List[str]:
        names = getattr(module, "__all__", None)
        if names is not None:
            return list(names)
        out = []
        for key, value in vars(module).items():
            if key.startswith("_"):
                continue
            if (inspect.isclass(value) or inspect.isfunction(value)) and value.__module__ == module.__name__:
                out.append(key)
        return out

    def module(self, module: Any, slug: str, source: str) -> Module:
        anchors = Anchors()
        doc = inspect.cleandoc(module.__doc__ or "")
        result = Module(lang="python", slug=slug, title=module.__name__, summary=first_sentence(doc), doc=doc,
                        doc_format="rst", code_lang="python", source=source,
                        usage=f"import {module.__name__}")
        names = self.public_names(module)
        # Grouped constants are listed once, in their group's table below.
        grouped = tuple(prefix for prefix, _, _ in PYTHON_CONSTANT_GROUPS) \
            if module.__name__ == "termite_tui" else ()
        for name in names:
            if grouped and name.startswith(grouped):
                continue
            value = getattr(module, name)
            if typing.get_origin(value) is not None:
                # A type alias, such as Severity = Literal[...].
                result.items.append(Item(kind="type", name=name, anchor=anchors(name),
                                         code=f"{name} = {_alias_text(value)}", source=source))
            elif inspect.isclass(value) and value.__name__ != name and value.__name__ in names:
                # Another public name for a class documented under its own name.
                result.items.append(Item(kind="alias", name=name, anchor=anchors(name),
                                         code=f"{name} = {value.__name__}",
                                         doc=f"Another name for :class:`{value.__name__}`.", source=source))
            elif inspect.isclass(value):
                result.items.append(self.cls(value, name, anchors))
            elif inspect.isfunction(value) or inspect.isbuiltin(value):
                result.items.append(self.function(value, name, name, anchors, "function"))
            else:
                result.items.append(Item(kind="constant", name=name, anchor=anchors(name),
                                         code=f"{name}: {type(value).__name__}", source=source))
        if module.__name__ == "termite_tui":
            for prefix, title, group_doc in PYTHON_CONSTANT_GROUPS:
                rows = [(key, hex(value) if prefix == "CAP_" else str(value), "")
                        for key, value in vars(module).items()
                        if key.startswith(prefix) and isinstance(value, int)]
                if rows:
                    result.items.append(Item(kind="constants", name=title, anchor=anchors(prefix.rstrip("_")),
                                             doc=group_doc, source=source, rows=rows))
        return result

    def function(self, func: Any, name: str, display: str, anchors: Anchors, kind: str,
                 drop_first: bool = False, owner: Optional[type] = None) -> Item:
        path, line = _source_of(func)
        prefix = "async " if inspect.iscoroutinefunction(func) else ""
        doc = _own_doc(func) or (_inherited_doc(owner, name) if owner else "")
        return Item(kind=kind, name=display, anchor=anchors(display),
                    code=prefix + "def " + python_signature(func, name, drop_first),
                    doc=doc, source=path, line=line, documented=bool(doc))

    def cls(self, cls: type, display: str, anchors: Anchors) -> Item:
        path, line = _source_of(cls)
        bases = [base for base in cls.__bases__ if base is not object]
        base_text = ", ".join(_clean_annotation(base) if base.__module__ != "builtins" else base.__name__
                              for base in bases)
        header = f"class {cls.__name__}({base_text})" if base_text else f"class {cls.__name__}"
        code = header
        is_enum = issubclass(cls, enum.Enum)
        if not is_enum and "__init__" in cls.__dict__ and inspect.isfunction(cls.__dict__["__init__"]):
            code += "\n" + python_signature(cls.__dict__["__init__"], cls.__name__, True)
        elif not is_enum and not issubclass(cls, BaseException):
            try:
                if inspect.signature(cls).parameters:
                    code += "\n" + python_signature(cls, cls.__name__, False)
            except (TypeError, ValueError):
                pass
        doc = _own_doc(cls)
        kind = "enum" if is_enum else "exception" if issubclass(cls, BaseException) else "class"
        item = Item(kind=kind, name=display, anchor=anchors(display), code=code, doc=doc,
                    source=path, line=line, documented=bool(doc))
        if is_enum:
            item.rows = [(member.name, repr(member.value), "") for member in cls]  # type: ignore[attr-defined]
        annotations = cls.__dict__.get("__annotations__", {})
        for key, value in cls.__dict__.items():
            if key.startswith("_") or (is_enum and key in cls.__members__):  # type: ignore[attr-defined]
                continue
            qual = f"{display}.{key}"
            if isinstance(value, (staticmethod, classmethod)):
                func = value.__func__
                child = self.function(func, key, qual, anchors, "classmethod" if isinstance(value, classmethod)
                                      else "staticmethod", drop_first=isinstance(value, classmethod), owner=cls)
                item.children.append(child)
            elif inspect.isfunction(value):
                item.children.append(self.function(value, key, qual, anchors, "method", drop_first=True,
                                                   owner=cls))
            elif isinstance(value, property):
                getter = value.fget
                hint = ""
                if getter is not None:
                    try:
                        returned = inspect.signature(getter).return_annotation
                        if returned is not inspect.Signature.empty:
                            hint = f": {_clean_annotation(returned)}"
                    except (TypeError, ValueError):
                        pass
                doc = inspect.cleandoc(value.__doc__ or "") or _inherited_doc(cls, key)
                kind = "property" if value.fset is None else "property (settable)"
                path_, line_ = _source_of(getter) if getter else ("", 0)
                item.children.append(Item(kind=kind, name=qual, anchor=anchors(qual), code=f"{key}{hint}",
                                          doc=doc, source=path_, line=line_, documented=bool(doc)))
            elif inspect.isclass(value) and value.__qualname__.endswith(f"{cls.__name__}.{key}"):
                item.children.append(self.cls(value, qual, anchors))
            elif type(value).__name__ in ("reactive", "var") and type(value).__module__.startswith("termite_tui"):
                default = getattr(value, "_default", None)
                shown = "…" if callable(default) else _default(default)
                hint = annotations.get(key)
                hint_text = f": {_clean_annotation(hint)}" if hint is not None else ""
                item.children.append(Item(kind=type(value).__name__, name=qual, anchor=anchors(qual),
                                          code=f"{key}{hint_text} = {type(value).__name__}({shown})"))
            elif key in annotations or isinstance(value, (int, float, str, bool, tuple, list, dict, frozenset)):
                hint = annotations.get(key)
                hint_text = f": {_clean_annotation(hint)}" if hint is not None else ""
                shown = _default(value)
                item.children.append(Item(kind="attribute", name=qual, anchor=anchors(qual),
                                          code=f"{key}{hint_text} = {shown}"))
        # Annotated instance attributes without a class-level value (dataclass fields and declarations).
        for key, hint in annotations.items():
            if key.startswith("_") or key in cls.__dict__:
                continue
            qual = f"{display}.{key}"
            item.children.append(Item(kind="attribute", name=qual, anchor=anchors(qual),
                                      code=f"{key}: {_clean_annotation(hint)}"))
        return item


def python_reference() -> List[Module]:
    return PythonReference().build()


# ─── Go ────────────────────────────────────────────────────────────────────

GO_MODULE = "github.com/vanedaltro/termite/bindings/go"
GO_PACKAGES = [".", "tui", "tui/ui", "termitetest", "tui/tuitest"]


def find_go() -> Optional[str]:
    """GO from the environment, the repository-local toolchain, or go on PATH."""
    candidates = [os.environ.get("GO"), str(ROOT / "target/toolchains/go/bin/go"), shutil.which("go")]
    for candidate in candidates:
        if candidate and Path(candidate).is_file():
            return candidate
    return None


def go_reference(go: str) -> List[Module]:
    command = [go, "run", ".", "-root", str(ROOT / "bindings/go"), "-module", GO_MODULE, *GO_PACKAGES]
    env = dict(os.environ, GOFLAGS="-mod=mod", GOWORK="off", GOTOOLCHAIN="local")
    try:
        result = subprocess.run(command, cwd=ROOT / "site/godoc", capture_output=True, text=True, env=env,
                                check=False)
    except OSError as error:
        raise ApiReferenceError(f"cannot run {go}: {error}") from error
    if result.returncode != 0:
        raise ApiReferenceError(f"site/godoc failed:\n{result.stderr.strip()}")
    modules = []
    for package in json.loads(result.stdout):
        modules.append(_go_module(package))
    return modules


def _go_item(decl: Dict[str, Any], anchors: Anchors, owner: str = "") -> Item:
    names = decl["names"]
    kind = decl["kind"]
    if kind in ("const", "var") and len(names) > 1:
        display = ", ".join(names) if len(names) <= 3 else f"{names[0]}, … {names[-1]}"
        anchor_name = names[0]
    else:
        display = names[0]
        anchor_name = names[0]
    if kind == "method":
        display = f"{owner}.{names[0]}"
        anchor_name = display
    item = Item(kind=kind, name=display, anchor=anchors(anchor_name), code=decl["code"], doc=decl["doc"],
                source=f"bindings/go/{decl['file']}", line=decl["line"], documented=bool(decl["doc"].strip()))
    for extra in names[1:]:
        # Every name of a group resolves for doc links and search.
        item.rows.append((extra, "", ""))
    for child in (decl.get("consts") or []) + (decl.get("vars") or []) + (decl.get("funcs") or []):
        item.children.append(_go_item(child, anchors))
    for child in decl.get("methods") or []:
        item.children.append(_go_item(child, anchors, names[0]))
    return item


def _go_module(package: Dict[str, Any]) -> Module:
    anchors = Anchors()
    path = package["dir"]
    source = "bindings/go" if path == "." else f"bindings/go/{path}"
    slug = "termite" if path == "." else path.replace("/", "-")
    module = Module(lang="go", slug=slug, title=package["import_path"], summary=first_sentence(package["doc"]),
                    doc=package["doc"], doc_format="go", code_lang="go", source=source,
                    usage=f'import "{package["import_path"]}"')
    for decl in package["consts"] + package["vars"] + package["funcs"] + package["types"]:
        module.items.append(_go_item(decl, anchors))
    return module


# ─── C and C++ ─────────────────────────────────────────────────────────────

C_HEADERS = [
    ("c", "termite.h", "crates/termite-ffi/include/termite.h", '#include "termite.h"'),
    ("c", "termite_authoring.h", "bindings/c/termite_authoring.h", '#include "termite_authoring.h"'),
    ("cpp", "termite.hpp", "bindings/cpp/termite.hpp", '#include "termite.hpp"'),
    ("cpp", "termite_authoring.hpp", "bindings/cpp/termite_authoring.hpp", '#include "termite_authoring.hpp"'),
]
C_SUMMARIES = {
    "termite.h": "The stable C ABI: sessions, node submission, the document protocol, snapshots and the "
                 "embeddable event loop.",
    "termite_authoring.h": "Header-only helpers that write document-protocol requests into a caller-owned "
                           "buffer.",
    "termite.hpp": "A C++20 RAII wrapper over the C ABI: Session, Waker and Error.",
    "termite_authoring.hpp": "Header-only C++ helpers that build document-protocol requests as strings.",
}
# #define groups with a title, keyed by prefix.
C_DEFINE_GROUPS = [("TERMITE_CAP_", "Capability bits"), ("TERMITE_LOOP_", "Event-loop features"),
                   ("TERMITE_ABI_", "ABI version")]


class CParser:
    """Declarations and the comments directly above them in a C or C++ header."""

    def __init__(self, text: str, path: str, cpp: bool) -> None:
        self.text = text
        self.path = path
        self.cpp = cpp
        self.pos = 0
        self.anchors = Anchors()

    # Lexing helpers.

    def line_of(self, pos: int) -> int:
        return self.text.count("\n", 0, pos) + 1

    def skip_literal(self, pos: int) -> int:
        quote = self.text[pos]
        pos += 1
        while pos < len(self.text) and self.text[pos] != quote:
            pos += 2 if self.text[pos] == "\\" else 1
        return pos + 1

    def skip_comment(self, pos: int) -> int:
        if self.text.startswith("//", pos):
            end = self.text.find("\n", pos)
            return len(self.text) if end < 0 else end
        end = self.text.find("*/", pos + 2)
        return len(self.text) if end < 0 else end + 2

    def match_brace(self, pos: int) -> int:
        """Return the position after the brace that closes the one at pos."""
        depth = 0
        while pos < len(self.text):
            char = self.text[pos]
            if char in "\"'":
                pos = self.skip_literal(pos)
                continue
            if self.text.startswith(("//", "/*"), pos):
                pos = self.skip_comment(pos)
                continue
            if char == "{":
                depth += 1
            elif char == "}":
                depth -= 1
                if depth == 0:
                    return pos + 1
            pos += 1
        raise ApiReferenceError(f"{self.path}: unbalanced braces")

    def statement(self, pos: int) -> Tuple[str, int, str]:
        """Read a declaration up to ';' or '{' outside parentheses: (text, end, stop)."""
        depth = 0
        start = pos
        while pos < len(self.text):
            char = self.text[pos]
            if char in "\"'":
                pos = self.skip_literal(pos)
                continue
            if self.text.startswith(("//", "/*"), pos):
                pos = self.skip_comment(pos)
                continue
            if char in "([":
                depth += 1
            elif char in ")]":
                depth -= 1
            elif depth == 0 and char in ";{":
                return self.text[start:pos], pos, char
            pos += 1
        raise ApiReferenceError(f"{self.path}: unterminated declaration at line {self.line_of(start)}")

    # Comments.

    @staticmethod
    def clean_comment(raw: str) -> str:
        lines = []
        for line in raw.splitlines():
            line = line.strip()
            line = re.sub(r"^/\*+\s?|\s*\*+/$", "", line)
            line = re.sub(r"^///?\s?|^\*\s?", "", line)
            lines.append(line.rstrip())
        while lines and not lines[0].strip():
            lines.pop(0)
        while lines and not lines[-1].strip():
            lines.pop()
        return "\n".join(lines)

    def comments_and_space(self) -> Tuple[str, bool]:
        """Skip whitespace and comments; return the last adjacent comment block."""
        comment_parts: List[str] = []
        while self.pos < len(self.text):
            match = re.match(r"[ \t]*\n?", self.text[self.pos:])
            blank = re.match(r"(?:[ \t]*\n){2,}", self.text[self.pos:])
            if blank:
                comment_parts = []  # a blank line detaches earlier comments
                self.pos += blank.end()
                continue
            if match and match.end():
                self.pos += match.end()
                continue
            if self.text.startswith(("//", "/*"), self.pos):
                end = self.skip_comment(self.pos)
                comment_parts.append(self.clean_comment(self.text[self.pos:end]))
                self.pos = end
                continue
            break
        return "\n".join(comment_parts), bool(comment_parts)

    # Parsing.

    def parse(self) -> List[Item]:
        items, _ = self.block(scope="file", prefix="", default_public=True)
        return items

    def block(self, scope: str, prefix: str, default_public: bool) -> Tuple[List[Item], int]:
        items: List[Item] = []
        public = default_public
        while True:
            doc, _ = self.comments_and_space()
            if self.pos >= len(self.text):
                return items, self.pos
            text = self.text
            if text[self.pos] == "}":
                self.pos += 1
                end = text.find(";", self.pos) if scope == "class" else -1
                if end >= 0 and text[self.pos:end].strip() == "":
                    self.pos = end + 1
                return items, self.pos
            if text[self.pos] == "#":
                self.preprocessor(doc, items)
                continue
            access = re.match(r"(public|private|protected)\s*:(?!:)", text[self.pos:])
            if access:
                public = access.group(1) == "public"
                self.pos += access.end()
                continue
            start = self.pos
            decl, end, stop = self.statement(self.pos)
            decl = decl.strip()
            self.pos = end + 1
            line = self.line_of(start)
            if stop == "{" and re.match(r'extern\s+"C"$', decl):
                inner, _ = self.block("extern", prefix, True)
                items.extend(inner)
                continue
            if stop == "{" and (ns := re.match(r"namespace\s+([\w:]+)$", decl)):
                name = ns.group(1)
                if name == "detail" or name.endswith("::detail"):
                    self.pos = self.match_brace(end)
                    continue
                inner, _ = self.block("namespace", f"{prefix}{name}::", True)
                items.extend(inner)
                continue
            if stop == "{" and (cls := re.match(r"(?:template\s*<[^{]*>\s*)?(class|struct)\s+(\w+)\b([^;]*)$", decl)):
                keyword, name = cls.group(1), cls.group(2)
                qual = f"{prefix}{name}"
                anchor = self.anchors(qual.replace("termite::", "").replace("::", "."))
                children, _ = self.block("class", f"{qual}::", keyword == "struct")
                semicolon = self.text.find(";", self.pos)
                if semicolon >= 0 and self.text[self.pos:semicolon].strip() == "":
                    self.pos = semicolon + 1
                if public and scope != "function":
                    items.append(Item(kind=keyword, name=qual.replace("termite::", ""), anchor=anchor, code=decl, doc=doc,
                                      source=self.path, line=line, children=children, documented=bool(doc)))
                continue
            if stop == "{" and re.match(r"(typedef\s+)?enum\b", decl):
                close = self.match_brace(end)
                body = self.text[end + 1:close - 1]
                tail_end = self.text.find(";", close)
                tail = self.text[close:tail_end].strip()
                self.pos = tail_end + 1
                if public:
                    items.append(self.enum(decl, body, tail, doc, line))
                continue
            if stop == "{" and re.match(r"typedef\s+struct\b", decl):
                close = self.match_brace(end)
                tail_end = self.text.find(";", close)
                name = self.text[close:tail_end].strip()
                code = re.sub(r"\n\s*\n", "\n", self.text[start:tail_end + 1])
                self.pos = tail_end + 1
                items.append(Item(kind="struct", name=name, anchor=self.anchors(name), code=code, doc=doc,
                                  source=self.path, line=line, documented=bool(doc)))
                continue
            if stop == "{":
                # A function or constructor definition: keep the signature, skip the body.
                self.pos = self.match_brace(end)
                item = self.function(decl, doc, line, prefix, scope)
                if item and public:
                    items.append(item)
                continue
            # A declaration ending in ';'.
            if not public or re.match(r"(friend|using|static_assert)\b", decl) or not decl:
                continue
            if decl.startswith("typedef"):
                name_match = re.search(r"\(\s*\*\s*(\w+)\s*\)", decl) or re.search(r"(\w+)\s*$", decl)
                assert name_match
                name = name_match.group(1)
                items.append(Item(kind="type", name=name, anchor=self.anchors(name), code=decl + ";", doc=doc,
                                  source=self.path, line=line, documented=bool(doc)))
                continue
            item = self.function(decl, doc, line, prefix, scope)
            if item:
                items.append(item)
            elif scope == "class" and (member := re.match(r"(.+?)\b(\w+)\s*(?:=.*)?$", re.sub(r"\s+", " ", decl))):
                name = member.group(2)
                if not name.endswith("_"):
                    qual = f"{prefix}{name}".replace("termite::", "")
                    items.append(Item(kind="field", name=qual, anchor=self.anchors(qual.replace("::", ".")),
                                      code=re.sub(r"\s+", " ", decl) + ";", doc=doc, source=self.path, line=line,
                                      documented=True))  # described by the class comment

    def preprocessor(self, doc: str, items: List[Item]) -> None:
        """A #define group (consecutive lines), or a directive to skip."""
        rows: List[Tuple[str, str, str]] = []
        line = self.line_of(self.pos)
        while self.pos < len(self.text) and self.text[self.pos] == "#":
            end = self.text.find("\n", self.pos)
            end = len(self.text) if end < 0 else end
            directive = self.text[self.pos:end]
            self.pos = end + 1
            define = re.match(r"#\s*define\s+(\w+)\s+(.+)$", directive)
            if define:
                rows.append((define.group(1), define.group(2).strip(), ""))
            if self.text[self.pos:self.pos + 1] != "#":
                break
        if not rows:
            return
        prefix = os.path.commonprefix([name for name, _, _ in rows])
        title = next((label for start, label in C_DEFINE_GROUPS if prefix.startswith(start)), None)
        if title is None:
            title = rows[0][0] if len(rows) == 1 else f"{prefix}*"
        items.append(Item(kind="macros", name=title, anchor=self.anchors(prefix.rstrip("_") or rows[0][0]),
                          doc=doc, source=self.path, line=line, rows=rows, documented=bool(doc)))

    def enum(self, decl: str, body: str, tail: str, doc: str, line: int) -> Item:
        rows: List[Tuple[str, str, str]] = []
        pending: List[str] = []
        for part in re.split(r"(/\*.*?\*/|//[^\n]*)|,", body, flags=re.DOTALL):
            if part is None:
                continue
            if part.startswith(("/*", "//")):
                pending.append(self.clean_comment(part))
                continue
            entry = part.strip()
            if not entry:
                continue
            name, _, value = entry.partition("=")
            rows.append((name.strip(), value.strip(), " ".join(pending)))
            pending = []
        name = tail or (re.sub(r"^(typedef\s+)?enum\s*", "", decl).strip())
        title = name or self.group_title(doc)
        anchor = re.sub(r"\W+", "-", title.lower()) if title else f"enum-{rows[0][0]}"
        return Item(kind="enum", name=title or f"enum {{ {rows[0][0]}, … }}", anchor=self.anchors(anchor), doc=doc,
                    source=self.path, line=line, rows=rows, documented=bool(doc))

    @staticmethod
    def group_title(doc: str) -> str:
        match = re.match(r"([A-Z][^.:\n]{2,40})[.:]", doc)
        return match.group(1) if match else ""

    def function(self, decl: str, doc: str, line: int, prefix: str, scope: str) -> Optional[Item]:
        decl = re.sub(r"\s+", " ", decl).strip()
        # A leading [[deprecated(...)]] or TERMITE_AUTHORING_DEPRECATED(...)
        # stays in the displayed declaration but not in the name lookup.
        attributes = re.match(r"(?:(?:\[\[.*?\]\]|TERMITE_\w*DEPRECATED\([^)]*\))\s*)*", decl)
        prefix_attributes = attributes.group(0) if attributes else ""
        decl = decl[len(prefix_attributes):]
        # Drop a constructor's member initializer list.
        depth = 0
        for index, char in enumerate(decl):
            if char == "(":
                depth += 1
            elif char == ")":
                depth -= 1
                if depth == 0:
                    rest = decl[index + 1:]
                    init = re.match(r"\s*(?:const\s*)?(?:noexcept\s*)?:(?!:)", rest)
                    if init:
                        cut = index + 1 + init.start()
                        qualifiers = re.match(r"\s*((?:const\s*)?(?:noexcept\s*)?)", rest).group(1).strip()
                        decl = (decl[:cut].rstrip() + " " + qualifiers).rstrip()
                    break
        name_match = re.search(r"(~?[\w]+|operator\s*[^\s(]+)\s*\(", decl)
        if not name_match:
            return None
        name = name_match.group(1)
        if name.endswith("_"):
            return None
        decl = re.sub(r"^(?:static\s+inline|inline)\s+", "", decl)
        if scope == "class":
            decl = re.sub(r"^static\s+inline\s+", "static ", decl)
        qual = f"{prefix}{name}"
        kind = "function"
        if scope == "class":
            owner = prefix.rstrip(":").split("::")[-1]
            kind = "constructor" if name == owner else "destructor" if name.startswith("~") else "method"
            if decl.startswith("static "):
                kind = "static method"
        elif not decl.split("(")[0].strip().count(" ") and "(" in decl:
            return None
        display = qual.replace("termite::", "")
        decl = prefix_attributes + decl
        return Item(kind=kind, name=display, anchor=display.replace("::", "."), code=decl + ";", doc=doc, source=self.path,
                    line=line, documented=bool(doc))


def merge_overloads(items: List[Item], anchors: Anchors) -> List[Item]:
    """Join same-named neighbours (overloads) into one item; give each a unique anchor."""
    merged: List[Item] = []
    by_name: Dict[str, Item] = {}
    for item in items:
        item.children = merge_overloads(item.children, anchors)
        if item.name in by_name and item.kind in ("method", "constructor", "function", "static method"):
            previous = by_name[item.name]
            previous.code += "\n" + item.code
            if item.doc and item.doc not in previous.doc:
                previous.doc = f"{previous.doc}\n\n{item.doc}".strip()
            previous.documented = previous.documented or item.documented
            continue
        if item.kind in ("method", "constructor", "destructor", "function", "static method"):
            item.anchor = anchors(item.anchor.replace("~", "") + ("-destructor" if item.kind == "destructor" else ""))
            by_name[item.name] = item
        merged.append(item)
    return merged


def c_reference() -> List[Module]:
    modules = []
    for lang, name, path, usage in C_HEADERS:
        file = ROOT / path
        if not file.is_file():
            raise ApiReferenceError(f"referenced file does not exist: {path}")
        text = file.read_text(encoding="utf-8")
        parser = CParser(text, path, cpp=lang == "cpp")
        items = parser.parse()
        items = merge_overloads(items, parser.anchors)
        # The header's own leading comment, if any, describes the file.
        stem = name.replace(".", "-")
        modules.append(Module(lang=lang, slug=stem, title=name, summary=C_SUMMARIES[name],
                              doc=C_SUMMARIES[name], doc_format="c", code_lang=lang, source=path,
                              usage=usage, items=items))
    return modules


def undocumented(modules: List[Module]) -> List[str]:
    """Items that could carry a doc comment and have none."""
    return [f"{module.title}: {item.name}" for module in modules for item in module.walk()
            if not item.documented]


if __name__ == "__main__":
    # Print each reference's undocumented items: python3 site/apiref.py [python|go|c]
    wanted = sys.argv[1:] or ["python", "go", "c"]
    found: List[Module] = []
    if "python" in wanted:
        found += python_reference()
    if "go" in wanted:
        go = find_go()
        if go is None:
            sys.exit("no Go toolchain: set GO or install Go")
        found += go_reference(go)
    if "c" in wanted:
        found += c_reference()
    gaps = undocumented(found)
    for module in found:
        print(f"{module.lang:6} {module.title}: {sum(1 for _ in module.walk())} items")
    print("\n".join(gaps) or "every item is documented")
    sys.exit(1 if gaps else 0)
