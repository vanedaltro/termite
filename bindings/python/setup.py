"""Build `termite-tui` as a platform wheel that carries the native library.

The package is pure Python over ctypes, but each wheel bundles the Termite
shared library, so it is tagged for one platform (`py3-none-<platform>`)
instead of `py3-none-any`. Build it with build-wheel.sh, which stages the
library next to `__init__.py` first.
"""

from pathlib import Path
import sys

from setuptools import Distribution, setup
from setuptools.command.bdist_wheel import bdist_wheel

if sys.platform == "win32":
    LIBRARY = "termite_ffi.dll"
elif sys.platform == "darwin":
    LIBRARY = "libtermite_ffi.dylib"
else:
    LIBRARY = "libtermite_ffi.so"


class BinaryDistribution(Distribution):
    """Install into platlib and mark the wheel non-pure: it ships a binary."""

    def has_ext_modules(self):
        return True


class PlatformWheel(bdist_wheel):
    """Tag the wheel `py3-none-<platform>`: ctypes needs no CPython ABI."""

    def get_tag(self):
        _, _, platform = super().get_tag()
        return "py3", "none", platform

    def run(self):
        if not (Path(__file__).parent / "termite_tui" / LIBRARY).is_file():
            sys.exit(f"termite_tui/{LIBRARY} is missing: build wheels with bindings/python/build-wheel.sh")
        super().run()


setup(distclass=BinaryDistribution, cmdclass={"bdist_wheel": PlatformWheel})
