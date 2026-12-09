//go:build termite_pkgconfig

package termite

// Building with `-tags termite_pkgconfig` takes the compiler and linker flags
// from the termite.pc file that ships in the release archives and in the
// Homebrew and vcpkg packages, instead of CGO_CFLAGS and CGO_LDFLAGS. Put its
// directory on PKG_CONFIG_PATH.

/*
#cgo pkg-config: termite
*/
import "C"
