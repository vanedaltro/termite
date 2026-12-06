# vcpkg overlay port for the prebuilt Termite C library.
#
# This is a template: packaging/render.py fills in @VERSION@, @BASE_URL@ and
# the archive SHA-512 checksums from a release's C library archives. It is not
# submitted to the vcpkg registry; use the rendered directory as an overlay:
#   vcpkg install termite --overlay-ports=<rendered>/vcpkg
#
# The release library is an optimized shared library, so the port installs
# release files only.
set(VCPKG_BUILD_TYPE release)
vcpkg_check_linkage(ONLY_DYNAMIC_LIBRARY)

if(VCPKG_TARGET_ARCHITECTURE STREQUAL "x64")
    set(arch x86_64)
elseif(VCPKG_TARGET_ARCHITECTURE STREQUAL "arm64")
    set(arch aarch64)
else()
    message(FATAL_ERROR "termite has no prebuilt library for ${VCPKG_TARGET_ARCHITECTURE}")
endif()

if(VCPKG_TARGET_IS_WINDOWS)
    set(target "${arch}-pc-windows-msvc")
    set(extension zip)
elseif(VCPKG_TARGET_IS_OSX)
    set(target "${arch}-apple-darwin")
    set(extension tar.gz)
elseif(VCPKG_TARGET_IS_LINUX)
    set(target "${arch}-unknown-linux-gnu")
    set(extension tar.gz)
else()
    message(FATAL_ERROR "termite has no prebuilt library for this platform")
endif()

set(sha512_x86_64-pc-windows-msvc "@SHA512:x86_64-pc-windows-msvc@")
set(sha512_aarch64-pc-windows-msvc "@SHA512:aarch64-pc-windows-msvc@")
set(sha512_x86_64-apple-darwin "@SHA512:x86_64-apple-darwin@")
set(sha512_aarch64-apple-darwin "@SHA512:aarch64-apple-darwin@")
set(sha512_x86_64-unknown-linux-gnu "@SHA512:x86_64-unknown-linux-gnu@")
set(sha512_aarch64-unknown-linux-gnu "@SHA512:aarch64-unknown-linux-gnu@")

set(name "termite-${VERSION}-${target}")
vcpkg_download_distfile(ARCHIVE
    URLS "@BASE_URL@/${name}.${extension}"
    FILENAME "${name}.${extension}"
    SHA512 "${sha512_${target}}"
)
vcpkg_extract_source_archive(SOURCE_PATH ARCHIVE "${ARCHIVE}")

file(INSTALL "${SOURCE_PATH}/include/" DESTINATION "${CURRENT_PACKAGES_DIR}/include")
if(VCPKG_TARGET_IS_WINDOWS)
    file(INSTALL "${SOURCE_PATH}/bin/termite_ffi.dll" DESTINATION "${CURRENT_PACKAGES_DIR}/bin")
    file(INSTALL "${SOURCE_PATH}/lib/termite_ffi.dll.lib" DESTINATION "${CURRENT_PACKAGES_DIR}/lib")
else()
    file(GLOB libraries "${SOURCE_PATH}/lib/libtermite_ffi.so" "${SOURCE_PATH}/lib/libtermite_ffi.dylib")
    file(INSTALL ${libraries} DESTINATION "${CURRENT_PACKAGES_DIR}/lib")
endif()
file(INSTALL "${SOURCE_PATH}/lib/pkgconfig/termite.pc" DESTINATION "${CURRENT_PACKAGES_DIR}/lib/pkgconfig")
vcpkg_fixup_pkgconfig()

file(INSTALL "${CMAKE_CURRENT_LIST_DIR}/usage" DESTINATION "${CURRENT_PACKAGES_DIR}/share/${PORT}")
vcpkg_install_copyright(FILE_LIST "${SOURCE_PATH}/LICENSE-MIT" "${SOURCE_PATH}/LICENSE-APACHE")
