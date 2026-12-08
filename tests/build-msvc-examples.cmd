@echo off
rem Build the C and C++ examples with MSVC against termite_ffi.dll.
rem
rem Usage: tests\build-msvc-examples.cmd HEADER_DIR LIB_DIR OUT_DIR
rem
rem HEADER_DIR holds termite.h, termite_authoring.h, termite.hpp and
rem termite_authoring.hpp (the include directory of a release archive),
rem LIB_DIR holds the termite_ffi.dll.lib import
rem library, and OUT_DIR receives c-*.exe and cpp-*.exe for the counter,
rem quickstart and dashboard examples, plus the c-wake-poll.exe event-loop
rem test. Copy termite_ffi.dll next to them (or onto PATH) to run them.
rem Without cl.exe on PATH, the script loads the newest Visual Studio x64
rem build environment it finds, or the native ARM64 one when
rem TERMITE_MSVC_ARCH is arm64.
setlocal
if "%~3"=="" (
    echo usage: %~nx0 HEADER_DIR LIB_DIR OUT_DIR 1>&2
    exit /b 2
)
set "ROOT=%~dp0.."
set "HEADERS=%~f1"
set "IMPORT=%~f2\termite_ffi.dll.lib"
set "OUT=%~f3"
if not exist "%OUT%" mkdir "%OUT%"

where cl >nul 2>nul && goto build
set "VSCOMPONENT=Microsoft.VisualStudio.Component.VC.Tools.x86.x64"
set "VCVARS=vcvars64.bat"
if /i "%TERMITE_MSVC_ARCH%"=="arm64" set "VSCOMPONENT=Microsoft.VisualStudio.Component.VC.Tools.ARM64"
if /i "%TERMITE_MSVC_ARCH%"=="arm64" set "VCVARS=vcvarsarm64.bat"
for /f "usebackq tokens=*" %%i in (`"%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -requires %VSCOMPONENT% -property installationPath`) do set "VS=%%i"
if not defined VS goto missing
call "%VS%\VC\Auxiliary\Build\%VCVARS%" >nul || exit /b 1

:build
for %%e in (counter quickstart dashboard) do (
    cl -nologo -std:c11 -W4 -WX -utf-8 -I"%HEADERS%" "%ROOT%\examples\c\%%e.c" ^
        -Fo"%OUT%\c-%%e.obj" -Fe"%OUT%\c-%%e.exe" -link "%IMPORT%" || exit /b 1
    cl -nologo -std:c++20 -EHsc -W4 -WX -utf-8 -I"%HEADERS%" ^
        "%ROOT%\examples\cpp\%%e.cpp" -Fo"%OUT%\cpp-%%e.obj" -Fe"%OUT%\cpp-%%e.exe" -link "%IMPORT%" || exit /b 1
)
rem The event-loop test: a Win32 thread wakes a blocking poll and posts.
cl -nologo -std:c11 -W4 -WX -utf-8 -I"%HEADERS%" "%ROOT%\tests\c\wake_poll.c" ^
    -Fo"%OUT%\c-wake-poll.obj" -Fe"%OUT%\c-wake-poll.exe" -link "%IMPORT%" || exit /b 1
exit /b 0

:missing
echo cl.exe is not on PATH and no Visual Studio C++ installation was found 1>&2
exit /b 1
