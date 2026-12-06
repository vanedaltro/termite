@echo off
rem Build Lua 5.4 and the Termite Lua module with MSVC.
rem
rem Usage: tests\build-msvc-lua.cmd LUA_SOURCE HEADER_DIR LIB_DIR OUT_DIR
rem
rem LUA_SOURCE is an unpacked Lua 5.4 source release (the directory that
rem holds src\), HEADER_DIR holds termite.h, LIB_DIR holds the
rem termite_ffi.dll.lib import library, and OUT_DIR receives lua54.dll,
rem lua54.lib, lua.exe and the module termite.dll. Copy termite_ffi.dll into
rem OUT_DIR (or onto PATH) to run it; Lua finds termite.dll next to lua.exe.
rem Without cl.exe on PATH, the script loads the newest Visual Studio x64
rem build environment it finds, or the native ARM64 one when
rem TERMITE_MSVC_ARCH is arm64.
setlocal
if "%~4"=="" (
    echo usage: %~nx0 LUA_SOURCE HEADER_DIR LIB_DIR OUT_DIR 1>&2
    exit /b 2
)
set "ROOT=%~dp0.."
set "LUASRC=%~f1\src"
set "HEADERS=%~f2"
set "IMPORT=%~f3\termite_ffi.dll.lib"
set "OUT=%~f4"
if not exist "%LUASRC%\lua.h" (
    echo %LUASRC% has no lua.h 1>&2
    exit /b 1
)
if not exist "%OUT%\obj" mkdir "%OUT%\obj"

where cl >nul 2>nul && goto build
set "VSCOMPONENT=Microsoft.VisualStudio.Component.VC.Tools.x86.x64"
set "VCVARS=vcvars64.bat"
if /i "%TERMITE_MSVC_ARCH%"=="arm64" set "VSCOMPONENT=Microsoft.VisualStudio.Component.VC.Tools.ARM64"
if /i "%TERMITE_MSVC_ARCH%"=="arm64" set "VCVARS=vcvarsarm64.bat"
for /f "usebackq tokens=*" %%i in (`"%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -requires %VSCOMPONENT% -property installationPath`) do set "VS=%%i"
if not defined VS goto missing
call "%VS%\VC\Auxiliary\Build\%VCVARS%" >nul || exit /b 1

:build
rem The interpreter core as lua54.dll, the standard Windows build of Lua.
pushd "%OUT%\obj" || exit /b 1
cl -nologo -O2 -MD -W3 -DLUA_BUILD_AS_DLL -c "%LUASRC%\*.c" || (popd & exit /b 1)
rem lua.c is the interpreter's main program; luac.c is not needed.
move /y lua.obj "%OUT%\lua.obj" >nul || (popd & exit /b 1)
del luac.obj
link -nologo -dll -out:"%OUT%\lua54.dll" -implib:"%OUT%\lua54.lib" *.obj || (popd & exit /b 1)
popd
link -nologo -out:"%OUT%\lua.exe" "%OUT%\lua.obj" "%OUT%\lua54.lib" || exit /b 1
rem The Termite module, exporting luaopen_termite.
cl -nologo -O2 -MD -W3 -std:c11 -utf-8 -DLUA_BUILD_AS_DLL -I"%LUASRC%" -I"%HEADERS%" -LD ^
    "%ROOT%\bindings\lua\termite.c" -Fo"%OUT%\termite.obj" -Fe"%OUT%\termite.dll" ^
    -link -export:luaopen_termite "%OUT%\lua54.lib" "%IMPORT%" || exit /b 1
exit /b 0

:missing
echo cl.exe is not on PATH and no Visual Studio C++ installation was found 1>&2
exit /b 1
