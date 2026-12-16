#!/usr/bin/env python3
"""Check the release packaging: C archives, pkg-config files, the Homebrew
formula, the vcpkg port, the LuaRocks rockspec and the release workflow.

Usage: python3 tests/verify_packaging.py

Runs without Rust or a built library: the archive checks package stand-in
library files. The release workflow builds and installs the real artifacts
(see .github/workflows/release.yml).
"""

import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "packaging"))

import render  # noqa: E402

PACKAGE = ROOT / "packaging" / "scripts" / "package-c-archive.sh"
RELEASE = ROOT / ".github" / "workflows" / "release.yml"
BASH = shutil.which("bash")


def package(target, files, out, libs_private=None):
    """Run package-c-archive.sh on stand-in library files."""
    libdir = Path(out) / "build"
    libdir.mkdir(parents=True, exist_ok=True)
    for name in files:
        (libdir / name).write_bytes(b"stand-in " + name.encode())
    env = dict(os.environ)
    env.pop("TERMITE_LIBS_PRIVATE", None)
    if libs_private is not None:
        env["TERMITE_LIBS_PRIVATE"] = libs_private
    return subprocess.run([BASH, str(PACKAGE), target, "9.8.7", str(libdir), str(Path(out) / "dist")],
                          capture_output=True, text=True, env=env)


@unittest.skipUnless(BASH and sys.platform != "win32", "needs bash and tar on Linux or macOS")
class CArchiveTest(unittest.TestCase):
    def setUp(self):
        self.work = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.work)

    def unpack(self, target):
        archive = self.work / "dist" / f"termite-9.8.7-{target}.tar.gz"
        self.assertTrue(archive.is_file(), f"{archive.name} was not written")
        recorded = (archive.parent / (archive.name + ".sha256")).read_text().split()
        self.assertEqual(recorded, [hashlib.sha256(archive.read_bytes()).hexdigest(), archive.name])
        with tarfile.open(archive) as tar:
            names = sorted(tar.getnames())
            if hasattr(tarfile, "data_filter"):
                tar.extractall(self.work / "unpacked", filter="data")
            else:
                tar.extractall(self.work / "unpacked")
        top = f"termite-9.8.7-{target}"
        self.assertTrue(all(name == top or name.startswith(top + "/") for name in names), names)
        return self.work / "unpacked" / top, names

    def test_linux_gnu_archive_has_headers_licenses_and_pkg_config(self):
        target = "aarch64-unknown-linux-gnu"
        result = package(target, ["libtermite_ffi.so"], self.work)
        self.assertEqual(result.returncode, 0, result.stderr)
        prefix, names = self.unpack(target)
        for member in ["lib/libtermite_ffi.so", "lib/pkgconfig/termite.pc", "include/termite.h",
                       "include/termite_authoring.h", "include/termite.hpp", "include/termite_authoring.hpp",
                       "LICENSE-MIT", "LICENSE-APACHE", "README.md", "CHANGELOG.md"]:
            self.assertIn(f"termite-9.8.7-{target}/{member}", names)
        pc = (prefix / "lib" / "pkgconfig" / "termite.pc").read_text()
        self.assertIn("prefix=${pcfiledir}/../..\n", pc)
        self.assertIn("Version: 9.8.7\n", pc)
        self.assertIn("Libs: -L${libdir} -ltermite_ffi\n", pc)
        self.assertNotIn("Libs.private", pc)
        self.assertNotIn("@", pc)
        if shutil.which("pkg-config"):
            env = dict(os.environ, PKG_CONFIG_PATH=str(prefix / "lib" / "pkgconfig"))
            flags = subprocess.run(["pkg-config", "--cflags", "--libs", "termite"], capture_output=True,
                                   text=True, env=env, check=True).stdout.split()
            resolved = {os.path.realpath(flag[2:]) for flag in flags if flag[:2] in ("-I", "-L")}
            self.assertEqual(resolved, {os.path.realpath(prefix / "include"), os.path.realpath(prefix / "lib")})
            self.assertIn("-ltermite_ffi", flags)

    def test_musl_archive_ships_the_static_library_and_its_link_flags(self):
        target = "x86_64-unknown-linux-musl"
        result = package(target, ["libtermite_ffi.so", "libtermite_ffi.a"], self.work, "-lc")
        self.assertEqual(result.returncode, 0, result.stderr)
        prefix, names = self.unpack(target)
        self.assertIn(f"termite-9.8.7-{target}/lib/libtermite_ffi.a", names)
        self.assertIn(f"termite-9.8.7-{target}/lib/libtermite_ffi.so", names)
        self.assertIn("Libs.private: -lc\n", (prefix / "lib" / "pkgconfig" / "termite.pc").read_text())

    def test_musl_archive_requires_the_static_library(self):
        result = package("aarch64-unknown-linux-musl", ["libtermite_ffi.so"], self.work)
        self.assertNotEqual(result.returncode, 0)

    def test_unknown_target_is_refused(self):
        result = package("riscv64gc-unknown-linux-gnu", ["libtermite_ffi.so"], self.work)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("unsupported target", result.stderr)


class RenderTest(unittest.TestCase):
    def setUp(self):
        self.work = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.work)
        self.archives = self.work / "archives"
        self.archives.mkdir()
        self.digests = {}
        for target in render.TARGETS:
            path = self.archives / render.archive_name("9.8.7", target)
            data = f"archive for {target}".encode()
            path.write_bytes(data)
            self.digests[target] = (hashlib.sha256(data).hexdigest(), hashlib.sha512(data).hexdigest())
            (path.parent / (path.name + ".sha256")).write_text(f"{self.digests[target][0]}  {path.name}\n")

    def render(self, **options):
        return render.render("9.8.7", self.archives, self.work / "out", require_all=True, **options)

    def test_homebrew_formula_names_every_unix_archive_with_its_checksum(self):
        self.render()
        formula = (self.work / "out" / "homebrew" / "termite.rb").read_text()
        self.assertIn('version "9.8.7"', formula)
        for target in ["aarch64-apple-darwin", "x86_64-apple-darwin", "x86_64-unknown-linux-gnu",
                       "aarch64-unknown-linux-gnu"]:
            url = f"https://github.com/vanedaltro/termite/releases/download/v9.8.7/termite-9.8.7-{target}.tar.gz"
            self.assertIn(f'url "{url}"\n      sha256 "{self.digests[target][0]}"', formula)
        self.assertIn('inreplace lib/"pkgconfig/termite.pc"', formula)
        self.assertNotIn("@", formula.split("class Termite", 1)[1])

    def test_vcpkg_port_pins_sha512_checksums(self):
        self.render(base_url="http://127.0.0.1:8000/")
        port = self.work / "out" / "vcpkg" / "termite"
        manifest = json.loads((port / "vcpkg.json").read_text())
        self.assertEqual((manifest["name"], manifest["version"], manifest["license"]),
                         ("termite", "9.8.7", "MIT OR Apache-2.0"))
        portfile = (port / "portfile.cmake").read_text()
        self.assertIn('URLS "http://127.0.0.1:8000/${name}.${extension}"', portfile)
        for target in ["x86_64-pc-windows-msvc", "aarch64-pc-windows-msvc", "x86_64-apple-darwin",
                       "aarch64-apple-darwin", "x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu"]:
            self.assertIn(f'set(sha512_{target} "{self.digests[target][1]}")', portfile)
        self.assertTrue((port / "usage").is_file())
        self.assertIsNone(re.search(r"@[A-Z_0-9]+(:[a-z0-9_-]+)?@", portfile))

    def test_rockspec_is_pinned_to_the_release_tag(self):
        self.render()
        rockspec = (self.work / "out" / "luarocks" / "termite-tui-9.8.7-1.rockspec").read_text()
        self.assertIn('package = "termite-tui"', rockspec)
        self.assertIn('version = "9.8.7-1"', rockspec)
        self.assertIn('tag = "v9.8.7"', rockspec)
        self.assertNotIn("branch", rockspec)

    def test_release_candidate_rockspec_drops_the_hyphen(self):
        # LuaRocks reads the last hyphen as the revision, so 1.0.0-rc.1 is
        # spelled 1.0.0rc1, as in PEP 440; the source tag keeps the hyphen.
        versions = ["9.8.7", "9.8.7-rc.2", "9.8.7-beta.1", "9.8.7-alpha.3"]
        self.assertEqual([render.package_version(version) for version in versions],
                         ["9.8.7", "9.8.7rc2", "9.8.7b1", "9.8.7a3"])
        rockspec = render.release_rockspec("9.8.7-rc.2")
        self.assertIn('version = "9.8.7rc2-1"', rockspec)
        self.assertIn('tag = "v9.8.7-rc.2"', rockspec)

    def test_release_requires_every_archive(self):
        (self.archives / render.archive_name("9.8.7", "aarch64-pc-windows-msvc")).unlink()
        with self.assertRaisesRegex(SystemExit, "missing release archives: termite-9.8.7-aarch64-pc-windows-msvc.zip"):
            self.render()
        # A test render fills the missing checksum with zeros instead.
        render.render("9.8.7", self.archives, self.work / "partial")
        self.assertIn('set(sha512_aarch64-pc-windows-msvc "' + "0" * 128 + '")',
                      (self.work / "partial" / "vcpkg" / "termite" / "portfile.cmake").read_text())

    def test_checksum_files_must_match_the_archives(self):
        name = render.archive_name("9.8.7", "x86_64-unknown-linux-musl")
        (self.archives / (name + ".sha256")).write_text("0" * 64 + "  " + name + "\n")
        with self.assertRaisesRegex(SystemExit, "records"):
            self.render()

    def test_versions_are_checked(self):
        for version in ["v9.8.7", "9.8", "latest", "9.8.7; rm -rf /", "9.8.7-rc1", "9.8.7-dev.1"]:
            with self.assertRaises(SystemExit):
                render.render(version, self.archives, self.work / "bad")


class RockspecTest(unittest.TestCase):
    def test_scm_rockspec_builds_the_binding_sources(self):
        text = (ROOT / "packaging" / "luarocks" / "termite-tui-scm-1.rockspec").read_text()
        for source in re.findall(r'"(bindings/lua/[^"]+)"', text):
            self.assertTrue((ROOT / source).is_file(), source)
        self.assertIn('"bindings/lua/termite.c"', text)
        self.assertIn('termite_authoring = "bindings/lua/termite_authoring.lua"', text)
        self.assertIn('header = "termite.h"', text)

    def test_rock_is_named_termite_tui_for_lua_5_4_and_5_5(self):
        # D-27: the rock shares the termite-tui name, and the module names stay.
        self.assertEqual(sorted(path.name for path in (ROOT / "packaging" / "luarocks").iterdir()),
                         ["termite-tui-scm-1.rockspec"])
        text = (ROOT / "packaging" / "luarocks" / "termite-tui-scm-1.rockspec").read_text()
        self.assertIn('package = "termite-tui"', text)
        self.assertIn('"lua >= 5.4, < 5.6"', text)
        self.assertIn("      termite = {", text)
        workflow = RELEASE.read_text()
        self.assertNotRegex(workflow, r"termite-(scm|\$VERSION)-1\.rockspec")
        self.assertNotIn('termite-tui-$VERSION-1.rockspec', workflow)
        self.assertIn('termite-tui-$PACKAGE_VERSION-1.rockspec', workflow)


def jobs(workflow):
    """Split a workflow into {job id: job text} by its two-space job keys."""
    body = workflow.split("\njobs:\n", 1)[1]
    parts = re.split(r"^  ([A-Za-z0-9_-]+):\n", body, flags=re.M)
    return dict(zip(parts[1::2], parts[2::2]))


class ReleaseWorkflowTest(unittest.TestCase):
    def setUp(self):
        self.workflow = RELEASE.read_text()
        self.jobs = jobs(self.workflow)

    def test_every_archive_target_is_built_and_smoke_tested(self):
        for target in render.TARGETS:
            self.assertIn(target, self.workflow, f"release.yml does not build {target}")
        for script in ["smoke-c-archive.sh", "smoke-go-install.sh", "linux-container-build.sh",
                       "verify_python_wheel.sh", "render.py"]:
            self.assertIn(script, self.workflow)
        for platform in ["manylinux_2_28_x86_64", "manylinux_2_28_aarch64", "musllinux_1_2_x86_64",
                         "musllinux_1_2_aarch64"]:
            self.assertIn(platform, self.workflow)
        for runner in ["ubuntu-24.04-arm", "windows-11-arm"]:
            self.assertIn(runner, self.workflow)

    def test_existing_jobs_and_artifact_names_remain(self):
        for job in ["version", "c-library", "c-library-windows", "python-wheels", "python-wheel-windows",
                    "github-release", "crates-io", "pypi"]:
            self.assertIn(job, self.jobs)
        for artifact in ["c-library-${{ matrix.target }}", "python-wheel-${{ matrix.target }}"]:
            self.assertIn(artifact, self.workflow)

    def test_publishing_and_tagging_happen_only_in_tag_releases(self):
        publishing = re.compile(r"gh release create|git push|git tag |luarocks upload|cargo publish --locked -p|"
                                r"gh-action-pypi-publish")
        checked = set()
        for name, text in self.jobs.items():
            if not publishing.search(text):
                continue
            checked.add(name)
            condition = re.search(r"^    if: (.*)$", text, flags=re.M)
            gated = condition and "needs.version.outputs.release == 'true'" in condition.group(1)
            # A job that always runs must stop before publishing unless RELEASE is true.
            guarded = re.search(r'if \[ "\$RELEASE" != true \]', text) and "RELEASE: ${{ needs.version.outputs.release }}" in text
            self.assertTrue(gated or guarded, f"job {name} can publish or tag in a dry run")
        self.assertTrue({"github-release", "pypi", "luarocks", "crates-io"} <= checked, checked)
        self.assertIn("bindings/go/v", self.jobs["github-release"])

    def test_luarocks_upload_needs_the_secret_and_the_variable(self):
        luarocks = self.jobs["luarocks"]
        self.assertIn("LUAROCKS_API_KEY: ${{ secrets.LUAROCKS_API_KEY }}", luarocks)
        self.assertIn("PUBLISH_LUAROCKS: ${{ vars.PUBLISH_LUAROCKS }}", luarocks)
        self.assertIn("::notice::", luarocks)


if __name__ == "__main__":
    unittest.main(verbosity=1)
