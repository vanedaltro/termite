#!/usr/bin/env python3
"""Drive the cross-framework benchmark apps through a pseudo-terminal.

Every app (a dashboard, a 10,000-line log and a counter) exists for Ratatui,
Termite (Rust), Termite (Python app layer) and Textual. The runner starts each
one in a fresh pseudo-terminal of a fixed size, answers the terminal queries
the frameworks send at startup, and then sends one key per step. For each
step it records the time from writing the key to the last byte of output
before the terminal goes quiet, and the bytes written. When the app exits it
reads the process's peak resident memory from wait4(2).

  python3 benchmarks/compare/run.py --build           # build the apps, make the venv
  python3 benchmarks/compare/run.py --markdown        # run everything, print a table
  python3 benchmarks/compare/run.py --self-test       # check the runner itself

The method, the workloads and the latest results are in docs/benchmarks.md.
Unix only: it needs pty(7) and wait4(2).
"""

import argparse
import fcntl
import json
import os
import platform
import pty
import re
import select
import shutil
import signal
import statistics
import struct
import subprocess
import sys
import tempfile
import termios
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FRAMEWORKS = ("ratatui", "termite", "termite-python", "textual")
APPS = {"dashboard": "n", "log": "j", "counter": "+"}
TEXTUAL_REQUIREMENT = (HERE / "textual" / "requirements.txt").read_text().strip()

# Terminal queries the frameworks may wait on, and the replies of a plain
# VT220-class terminal: a cursor position report and primary attributes.
CURSOR_QUERY = b"\x1b[6n"
ATTRIBUTES_QUERIES = (b"\x1b[c", b"\x1b[0c")
ATTRIBUTES_REPLY = b"\x1b[?62;22c"


def target_dir():
    return Path(os.environ.get("CARGO_TARGET_DIR") or ROOT / "target")


def library_name():
    return "libtermite_ffi.dylib" if sys.platform == "darwin" else "libtermite_ffi.so"


def venv_python(venv):
    return venv / "bin" / "python3"


def build(venv):
    release = target_dir()
    for project in ("ratatui", "termite"):
        subprocess.run(["cargo", "build", "--release", "--locked", "--target-dir", str(release)],
                       cwd=HERE / project, check=True)
    subprocess.run(["cargo", "build", "--release", "--locked", "-p", "termite-tui-ffi",
                    "--target-dir", str(release)], cwd=ROOT, check=True)
    if not venv_python(venv).exists():
        subprocess.run([sys.executable, "-m", "venv", str(venv)], check=True)
    subprocess.run([str(venv_python(venv)), "-m", "pip", "install", "--quiet",
                    "-r", str(HERE / "textual" / "requirements.txt")], check=True)


def command(framework, app, venv):
    release = target_dir() / "release"
    env = dict(os.environ, TERM="xterm-256color", COLORTERM="truecolor", LANG="C.UTF-8",
               LC_ALL="C.UTF-8")
    env.pop("NO_COLOR", None)
    if framework == "ratatui":
        return [str(release / "compare-ratatui"), app], env
    if framework == "termite":
        return [str(release / "compare-termite"), app], env
    if framework == "termite-python":
        env["PYTHONPATH"] = str(ROOT / "bindings" / "python")
        env["TERMITE_LIBRARY"] = str(release / library_name())
        return [str(venv_python(venv)), str(HERE / "termite-python" / "apps.py"), app], env
    if framework == "textual":
        return [str(venv_python(venv)), str(HERE / "textual" / "apps.py"), app], env
    raise SystemExit(f"unknown framework {framework}")


class PtyApp:
    """A child process on a pseudo-terminal of a fixed size."""

    def __init__(self, argv, env, columns, rows):
        self.columns, self.rows = columns, rows
        self.started = time.perf_counter()
        pid, fd = pty.fork()
        if pid == 0:  # child
            try:
                fcntl.ioctl(0, termios.TIOCSWINSZ, struct.pack("HHHH", rows, columns, 0, 0))
                os.execvpe(argv[0], argv, env)
            finally:
                os._exit(127)
        self.pid, self.fd = pid, fd
        self.tail = b""
        self.total = 0
        self.status = None
        self.rusage = None

    def _answer(self, data):
        window = self.tail + data
        if CURSOR_QUERY in window:
            os.write(self.fd, b"\x1b[1;1R")
        if any(query in window for query in ATTRIBUTES_QUERIES):
            os.write(self.fd, ATTRIBUTES_REPLY)
        self.tail = window[-8:]

    def read_until_quiet(self, quiet, timeout):
        """Read until no byte arrives for `quiet` seconds. Returns the byte
        count and the time of the last byte (None when nothing arrived)."""
        count, last = 0, None
        deadline = time.perf_counter() + timeout
        while True:
            now = time.perf_counter()
            wait = quiet if last is None else last + quiet - now
            wait = min(wait, deadline - now)
            if last is None and now >= deadline:
                return count, None
            if wait <= 0:
                return count, last
            ready, _, _ = select.select([self.fd], [], [], wait)
            if not ready:
                if last is not None:
                    return count, last
                continue
            try:
                data = os.read(self.fd, 65536)
            except OSError:  # the child closed the terminal
                return count, last
            if not data:
                return count, last
            last = time.perf_counter()
            count += len(data)
            self.total += len(data)
            self._answer(data)

    def send(self, keys):
        os.write(self.fd, keys.encode())

    def finish(self, timeout=10.0):
        """Send `q`, drain the output and reap the child with its resource usage."""
        try:
            self.send("q")
        except OSError:
            pass
        deadline = time.perf_counter() + timeout
        while self.status is None:
            self.read_until_quiet(0.05, 0.1)
            pid, status, rusage = os.wait4(self.pid, os.WNOHANG)
            if pid:
                self.status, self.rusage = status, rusage
            elif time.perf_counter() > deadline:
                os.kill(self.pid, signal.SIGKILL)
                _, self.status, self.rusage = os.wait4(self.pid, 0)
        os.close(self.fd)
        return self.status


def peak_rss_bytes(rusage):
    # ru_maxrss is in bytes on macOS and in kibibytes on Linux.
    return rusage.ru_maxrss if sys.platform == "darwin" else rusage.ru_maxrss * 1024


def percentile(values, fraction):
    ordered = sorted(values)
    return ordered[min(len(ordered) - 1, int(round(fraction * (len(ordered) - 1))))]


def run_case(argv, env, key, steps, columns, rows, quiet, startup_quiet):
    app = PtyApp(argv, env, columns, rows)
    startup_bytes, first = app.read_until_quiet(startup_quiet, 60.0)
    if first is None:
        app.finish()
        raise RuntimeError(f"{' '.join(argv)} drew nothing")
    startup = first - app.started
    latencies, sizes = [], []
    for _ in range(steps):
        sent = time.perf_counter()
        app.send(key)
        size, last = app.read_until_quiet(quiet, 10.0)
        if last is None:
            app.finish()
            raise RuntimeError(f"{' '.join(argv)} did not redraw after {key!r}")
        latencies.append(last - sent)
        sizes.append(size)
    status = app.finish()
    if not os.WIFEXITED(status) or os.WEXITSTATUS(status) != 0:
        raise RuntimeError(f"{' '.join(argv)} exited with status {status}")
    return {
        "startup_ms": startup * 1e3,
        "startup_bytes": startup_bytes,
        "median_ms": statistics.median(latencies) * 1e3,
        "p95_ms": percentile(latencies, 0.95) * 1e3,
        "median_bytes": statistics.median(sizes),
        "total_bytes": app.total,
        "peak_rss_mib": peak_rss_bytes(app.rusage) / 2**20,
    }


def merge_runs(runs):
    """The median of each measurement over repeated runs."""
    return {name: statistics.median(run[name] for run in runs) for name in runs[0]}


def versions(venv):
    lock = (HERE / "ratatui" / "Cargo.lock").read_text()
    ratatui = re.search(r'name = "ratatui"\nversion = "([^"]+)"', lock)
    termite = re.search(r'^version = "([^"]+)"', (ROOT / "crates/termite/Cargo.toml").read_text(),
                        re.MULTILINE)
    info = {
        "ratatui": ratatui.group(1) if ratatui else None,
        "termite": termite.group(1) if termite else None,
        "textual": None,
        "python": None,
        "rustc": None,
    }
    python = venv_python(venv)
    if python.exists():
        probe = subprocess.run(
            [str(python), "-c",
             "import platform, importlib.metadata as m; "
             "print(m.version('textual')); print(platform.python_version())"],
            capture_output=True, text=True)
        if probe.returncode == 0:
            info["textual"], info["python"] = probe.stdout.split()
    if shutil.which("rustc"):
        info["rustc"] = subprocess.run(["rustc", "-V"], capture_output=True,
                                       text=True).stdout.strip()
    return info


def machine():
    info = {"platform": platform.platform(), "machine": platform.machine(),
            "cpus": os.cpu_count()}
    if sys.platform == "darwin":
        brand = subprocess.run(["sysctl", "-n", "machdep.cpu.brand_string"],
                               capture_output=True, text=True).stdout.strip()
        memory = subprocess.run(["sysctl", "-n", "hw.memsize"], capture_output=True,
                                text=True).stdout.strip()
        info["cpu"] = brand
        info["memory_gib"] = round(int(memory or 0) / 2**30)
    elif Path("/proc/cpuinfo").exists():
        names = re.findall(r"model name\s*:\s*(.+)", Path("/proc/cpuinfo").read_text())
        info["cpu"] = names[0] if names else platform.processor()
        total = re.search(r"MemTotal:\s*(\d+)", Path("/proc/meminfo").read_text())
        info["memory_gib"] = round(int(total.group(1)) / 2**20) if total else None
    return info


def markdown(results):
    lines = ["| App | Framework | Startup | Median per frame | p95 per frame | Bytes per frame "
             "| Peak memory |", "| --- | --- | ---: | ---: | ---: | ---: | ---: |"]
    for result in results:
        lines.append(
            f"| {result['app']} | {result['framework']} | {result['startup_ms']:.0f} ms "
            f"| {result['median_ms']:.2f} ms | {result['p95_ms']:.2f} ms "
            f"| {result['median_bytes']:.0f} | {result['peak_rss_mib']:.1f} MiB |")
    return "\n".join(lines)


SELF_TEST_APP = r"""
import os, sys, termios, tty
rows, columns = os.get_terminal_size()
tty.setraw(0)
sys.stdout.write("\x1b[6n"); sys.stdout.flush()
reply = b""
while not reply.endswith(b"R"):
    reply += os.read(0, 1)
sys.stdout.write("size %dx%d\r\n" % (columns, rows)); sys.stdout.flush()
count = 0
while True:
    key = os.read(0, 1)
    if key == b"q":
        break
    count += 1
    sys.stdout.write("\rcount %06d" % count); sys.stdout.flush()
"""


def self_test():
    """Run a tiny raw-mode app that asks for the cursor position, prints the
    terminal size, then prints a 13-byte counter per key."""
    with tempfile.TemporaryDirectory() as scratch:
        script = Path(scratch) / "app.py"
        script.write_text(SELF_TEST_APP)
        app = PtyApp([sys.executable, str(script)], dict(os.environ), 97, 31)
        startup, first = app.read_until_quiet(0.3, 10.0)
        assert first is not None, "the self-test app drew nothing"
        latencies, sizes = [], []
        for _ in range(5):
            sent = time.perf_counter()
            app.send("+")
            size, last = app.read_until_quiet(0.05, 5.0)
            assert last is not None and last >= sent
            latencies.append(last - sent)
            sizes.append(size)
        status = app.finish()
    assert os.WIFEXITED(status) and os.WEXITSTATUS(status) == 0, status
    assert startup >= len("size 97x31\r\n"), startup
    assert sizes == [13] * 5, sizes
    assert all(latency < 1.0 for latency in latencies), latencies
    assert peak_rss_bytes(app.rusage) > 1 << 20
    assert percentile([5, 1, 4, 2, 3], 0.95) == 5 and percentile([3, 1, 2], 0.5) == 2
    assert merge_runs([{"a": 1}, {"a": 5}, {"a": 2}]) == {"a": 2}
    print("self-test passed: size reported, cursor query answered, 13 bytes per step")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--build", action="store_true", help="build the apps and the venv, then exit")
    parser.add_argument("--self-test", action="store_true", help="check the runner and exit")
    parser.add_argument("--frameworks", default=",".join(FRAMEWORKS))
    parser.add_argument("--apps", default=",".join(APPS))
    parser.add_argument("--steps", type=int, default=100, help="keys sent per run")
    parser.add_argument("--repeat", type=int, default=3, help="runs per case; medians are kept")
    parser.add_argument("--size", default="120x40", help="terminal COLUMNSxROWS")
    parser.add_argument("--quiet-ms", type=float, default=100.0,
                        help="silence that ends a frame")
    parser.add_argument("--startup-quiet-ms", type=float, default=500.0,
                        help="silence that ends startup")
    parser.add_argument("--venv", type=Path, default=target_dir() / "compare-venv",
                        help="virtual environment with Textual")
    parser.add_argument("--json", type=Path, help="write the results and machine details here")
    parser.add_argument("--markdown", action="store_true", help="print a Markdown table")
    args = parser.parse_args()
    if args.self_test:
        self_test()
        return
    if args.build:
        build(args.venv)
        return
    columns, rows = (int(part) for part in args.size.split("x"))
    results = []
    for app in args.apps.split(","):
        for framework in args.frameworks.split(","):
            argv, env = command(framework, app, args.venv)
            runs = [run_case(argv, env, APPS[app], args.steps, columns, rows,
                             args.quiet_ms / 1e3, args.startup_quiet_ms / 1e3)
                    for _ in range(args.repeat)]
            result = {"app": app, "framework": framework, **merge_runs(runs)}
            results.append(result)
            print(f"{app:9} {framework:14} {result['median_ms']:8.2f} ms/frame "
                  f"{result['median_bytes']:8.0f} B/frame {result['peak_rss_mib']:7.1f} MiB",
                  file=sys.stderr)
    report = {
        "machine": machine(),
        "versions": versions(args.venv),
        "settings": {"size": args.size, "steps": args.steps, "repeat": args.repeat,
                     "quiet_ms": args.quiet_ms},
        "results": results,
    }
    if args.json:
        args.json.write_text(json.dumps(report, indent=2) + "\n")
    if args.markdown:
        print(json.dumps({"machine": report["machine"], "versions": report["versions"]},
                         indent=2))
        print(markdown(results))


if __name__ == "__main__":
    main()
