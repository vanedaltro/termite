## 1. Archives and pkg-config

- [x] 1.1 Add the relocatable pkg-config template and the shared archive script (all targets, musl static library, macOS `@rpath` install name, zip for Windows). [termite.pc.in](../../../../packaging/termite.pc.in), [package-c-archive.sh](../../../../packaging/scripts/package-c-archive.sh)
- [x] 1.2 Add the pkg-config based smoke test with emulation and static-link modes. [smoke-c-archive.sh](../../../../packaging/scripts/smoke-c-archive.sh)
- [x] 1.3 Add the container build script for musl archives and Linux wheels. [linux-container-build.sh](../../../../packaging/scripts/linux-container-build.sh)

## 2. Release workflow

- [x] 2.1 Add `aarch64-unknown-linux-gnu` and `x86_64-apple-darwin` archives, `c-library-musl`, and the arm64 entries of `c-library-windows`, `python-wheels` and `python-wheel-windows`; add `python-wheels-musl`; keep job and artifact names. [release.yml](../../../../.github/workflows/release.yml)
- [x] 2.2 Add the `packaging`, `homebrew` and `vcpkg` jobs and attach the rendered recipes to the release.
- [x] 2.3 Add the gated `luarocks` job and the Go submodule tag in `github-release`.
- [x] 2.4 Load the ARM64 MSVC environment in `build-msvc-examples.cmd`. [build-msvc-examples.cmd](../../../../tests/build-msvc-examples.cmd)

## 3. Recipes

- [x] 3.1 Homebrew formula template. [termite.rb](../../../../packaging/homebrew/termite.rb)
- [x] 3.2 vcpkg overlay port template. [portfile.cmake](../../../../packaging/vcpkg/termite/portfile.cmake)
- [x] 3.3 LuaRocks rockspec. [termite-scm-1.rockspec](../../../../packaging/luarocks/termite-scm-1.rockspec)
- [x] 3.4 Renderer with checksum cross-checks. [render.py](../../../../packaging/render.py)

## 4. Go

- [x] 4.1 Add `cmd/termite-install` with checksum verification, safe extraction, reuse and `-force`. [main.go](../../../../bindings/go/cmd/termite-install/main.go)
- [x] 4.2 Add the `termite_pkgconfig` build tag. [pkgconfig.go](../../../../bindings/go/pkgconfig.go)
- [x] 4.3 Add the end-to-end installer smoke test. [smoke-go-install.sh](../../../../packaging/scripts/smoke-go-install.sh)

## 5. Lua on Windows

- [x] 5.1 Add the MSVC build of Lua 5.4 and the module. [build-msvc-lua.cmd](../../../../tests/build-msvc-lua.cmd)
- [x] 5.2 Run the Lua counter and the fixture replays in the Windows CI job. [foundation.yml](../../../../.github/workflows/foundation.yml)

## 6. Verification

- [x] 6.1 Installer unit tests: targets, versions, verification, tampering, unsafe archives, zip, reuse and JSON output. [main_test.go](../../../../bindings/go/cmd/termite-install/main_test.go)
- [x] 6.2 Packaging tests: archive layout, pkg-config resolution, refused targets, rendering, release completeness and dry-run gating of every publishing job. [verify_packaging.py](../../../../tests/verify_packaging.py)
- [x] 6.3 `just packaging` and `just archive-check`; run the packaging test in the Linux and macOS consumer jobs.
- [x] 6.4 Locally on macOS arm64: package and smoke-test the archive, install the rendered formula from a local tap and run `brew test`, build the rock against the archive and against the Homebrew library, and install the archive with the Go installer.

## 7. Documentation

- [x] 7.1 One-command installs and the platform table in `docs/install.md`; Lua on Windows.
- [x] 7.2 Support matrix, Go guide, README, CONTRIBUTING, CHANGELOG and roadmap.
