## ADDED Requirements

### Requirement: Windows library and wheel
Termite SHALL build the C ABI on Windows as `termite_ffi.dll` with the `termite_ffi.dll.lib` import library, and SHALL release them with the C and C++ headers as an `x86_64-pc-windows-msvc` zip archive with a SHA-256 checksum. The Python binding SHALL load `termite_ffi.dll` from its package directory or from `TERMITE_LIBRARY`, and the release SHALL include a `win_amd64` wheel that bundles the DLL.

#### Scenario: Build C and C++ clients with MSVC
- GIVEN the packaged headers and import library
- WHEN the C and C++ counter, quick start and dashboard examples are compiled with MSVC at warning level 4 with warnings as errors
- THEN they SHALL build and, with the DLL beside them, run headless with the expected actions

#### Scenario: Install the Windows wheel
- GIVEN the `win_amd64` wheel and a fresh virtual environment for Python 3.9 or 3.13 on Windows
- WHEN the wheel is installed and run without `TERMITE_LIBRARY`
- THEN it SHALL load its bundled `termite_ffi.dll` and run the headless counter with the expected actions
